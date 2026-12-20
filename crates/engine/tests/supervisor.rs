use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::{Duration, Instant};
use veyra_domain::State;
use veyra_engine::supervisor::{PairError, PairState, PairSupervisor};

#[test]
fn child_fixture() {
    match std::env::var("VEYRA_PAIR_FIXTURE").as_deref() {
        Ok("wait") => thread::sleep(Duration::from_secs(5)),
        Ok("delayed_exit") => {
            thread::sleep(Duration::from_millis(200));
            std::process::exit(23);
        }
        Ok("noisy") => {
            for _ in 0..256 {
                std::io::stdout().write_all(&[b'x'; 8192]).unwrap();
                std::io::stderr().write_all(&[b'x'; 8192]).unwrap();
            }
            thread::sleep(Duration::from_secs(5));
        }
        _ => {}
    }
}

fn spec(mode: &str) -> (PathBuf, Vec<OsString>, Vec<(OsString, OsString)>) {
    (
        std::env::current_exe().unwrap(),
        ["--exact", "child_fixture", "--nocapture"]
            .into_iter()
            .map(Into::into)
            .collect(),
        vec![("VEYRA_PAIR_FIXTURE".into(), mode.into())],
    )
}

fn entry(pair: &mut PairSupervisor, mode: &str, timeout: Duration, cancel: &AtomicBool) {
    let (program, args, env) = spec(mode);
    pair.start_entry(&program, &args, &env, timeout, cancel)
        .unwrap();
}

fn exit(pair: &mut PairSupervisor, mode: &str, timeout: Duration, cancel: &AtomicBool) {
    let (program, args, env) = spec(mode);
    pair.start_exit(&program, &args, &env, timeout, cancel)
        .unwrap();
}

fn wait_failure(pair: &mut PairSupervisor, cancel: &AtomicBool) -> PairError {
    let until = Instant::now() + Duration::from_secs(3);
    loop {
        if let Err(error) = pair.poll(cancel) {
            return error;
        }
        assert!(Instant::now() < until, "fixture exit not observed");
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn explicit_observations_are_ordered_but_never_connect() {
    let cancel = AtomicBool::new(false);
    let mut pair = PairSupervisor::default();
    let (program, args, env) = spec("wait");
    assert_eq!(
        pair.start_exit(&program, &args, &env, Duration::from_secs(1), &cancel),
        Err(PairError::InvalidTransition)
    );
    entry(&mut pair, "wait", Duration::from_secs(2), &cancel);
    assert_eq!(pair.state(), PairState::StartingEntry);
    assert_eq!(pair.modeled_state(), State::EstablishingEntry);
    assert_eq!(
        pair.begin_verification(&cancel),
        Err(PairError::InvalidTransition)
    );
    pair.observe_entry_ready(&cancel).unwrap();
    exit(&mut pair, "noisy", Duration::from_secs(2), &cancel);
    assert_eq!(pair.state(), PairState::StartingExit);
    pair.observe_exit_ready(&cancel).unwrap();
    assert_eq!(pair.state(), PairState::ExitReady);
    pair.begin_verification(&cancel).unwrap();
    assert_eq!(pair.state(), PairState::VerifyingChain);
    assert_eq!(pair.modeled_state(), State::EstablishingEntry);
    pair.stop().unwrap();
    assert_eq!(pair.state(), PairState::Stopped);
    assert_eq!(pair.modeled_state(), State::Disconnected);
    assert_eq!(pair.direct_child_ids(), (None, None));
}

#[test]
fn starting_entry_timeout_reaps_the_direct_child() {
    let cancel = AtomicBool::new(false);
    let mut pair = PairSupervisor::default();
    entry(&mut pair, "wait", Duration::from_millis(40), &cancel);
    thread::sleep(Duration::from_millis(70));
    assert_eq!(pair.poll(&cancel), Err(PairError::StartTimeout));
    assert_eq!(pair.state(), PairState::Failed);
    assert_eq!(pair.direct_child_ids(), (None, None));
    pair.stop().unwrap();
}

#[test]
fn cancelling_startup_stops_without_classifying_a_crash() {
    let mut pair = PairSupervisor::default();
    let cancelled = AtomicBool::new(false);
    entry(&mut pair, "wait", Duration::from_secs(2), &cancelled);
    cancelled.store(true, std::sync::atomic::Ordering::Release);
    assert_eq!(pair.poll(&cancelled), Err(PairError::Cancelled));
    assert_eq!(pair.state(), PairState::Stopped);
    assert_eq!(pair.direct_child_ids(), (None, None));
}

#[test]
fn either_unexpected_exit_stops_the_other_and_recovery_starts_fresh() {
    for failed_entry in [true, false] {
        let cancel = AtomicBool::new(false);
        let mut pair = PairSupervisor::default();
        entry(
            &mut pair,
            if failed_entry { "delayed_exit" } else { "wait" },
            Duration::from_secs(2),
            &cancel,
        );
        pair.observe_entry_ready(&cancel).unwrap();
        exit(
            &mut pair,
            if failed_entry { "wait" } else { "delayed_exit" },
            Duration::from_secs(2),
            &cancel,
        );
        pair.observe_exit_ready(&cancel).unwrap();
        pair.begin_verification(&cancel).unwrap();
        let error = wait_failure(&mut pair, &cancel);
        assert_eq!(
            error,
            if failed_entry {
                PairError::EntryExited(Some(23))
            } else {
                PairError::ExitExited(Some(23))
            }
        );
        assert_eq!(pair.state(), PairState::Failed);
        assert_eq!(pair.modeled_state(), State::Failed);
        assert_eq!(pair.direct_child_ids(), (None, None));
        pair.stop().unwrap();
        entry(&mut pair, "wait", Duration::from_secs(2), &cancel);
        assert_eq!(pair.state(), PairState::StartingEntry);
        pair.stop().unwrap();
    }
}

#[test]
fn failed_exit_spawn_cleans_up_entry() {
    let cancel = AtomicBool::new(false);
    let mut pair = PairSupervisor::default();
    entry(&mut pair, "wait", Duration::from_secs(2), &cancel);
    pair.observe_entry_ready(&cancel).unwrap();
    assert!(matches!(
        pair.start_exit(
            std::path::Path::new("relative"),
            &[],
            &[],
            Duration::from_secs(1),
            &cancel
        ),
        Err(PairError::Process(_))
    ));
    assert_eq!(pair.state(), PairState::Failed);
    assert_eq!(pair.direct_child_ids(), (None, None));
}

#[test]
fn duplicate_start_is_rejected_and_cancellation_during_exit_start_cleans_both() {
    let cancel = AtomicBool::new(false);
    let mut pair = PairSupervisor::default();
    entry(&mut pair, "wait", Duration::from_secs(2), &cancel);
    let (program, args, env) = spec("wait");
    assert_eq!(
        pair.start_entry(&program, &args, &env, Duration::from_secs(2), &cancel),
        Err(PairError::InvalidTransition)
    );
    pair.observe_entry_ready(&cancel).unwrap();
    exit(&mut pair, "wait", Duration::from_secs(2), &cancel);
    cancel.store(true, std::sync::atomic::Ordering::Release);
    assert_eq!(pair.observe_exit_ready(&cancel), Err(PairError::Cancelled));
    assert_eq!(pair.state(), PairState::Stopped);
    assert_eq!(pair.modeled_state(), State::Disconnected);
    assert_eq!(pair.direct_child_ids(), (None, None));
    pair.stop().unwrap();
}

#[test]
fn exit_readiness_timeout_stops_both_children() {
    let cancel = AtomicBool::new(false);
    let mut pair = PairSupervisor::default();
    entry(&mut pair, "wait", Duration::from_secs(2), &cancel);
    pair.observe_entry_ready(&cancel).unwrap();
    exit(&mut pair, "wait", Duration::from_millis(40), &cancel);
    thread::sleep(Duration::from_millis(70));
    assert_eq!(pair.poll(&cancel), Err(PairError::StartTimeout));
    assert_eq!(pair.state(), PairState::Failed);
    assert_eq!(pair.modeled_state(), State::Failed);
    assert_eq!(pair.direct_child_ids(), (None, None));
}

#[test]
fn background_monitor_detects_exit_without_caller_polling() {
    use veyra_engine::monitor::PairMonitor;
    let cancel = AtomicBool::new(false);
    let mut pair = PairSupervisor::default();
    entry(&mut pair, "wait", Duration::from_secs(2), &cancel);
    pair.observe_entry_ready(&cancel).unwrap();
    exit(&mut pair, "delayed_exit", Duration::from_secs(2), &cancel);
    pair.observe_exit_ready(&cancel).unwrap();
    pair.begin_verification(&cancel).unwrap();
    let mut monitor = PairMonitor::start(pair, Duration::from_millis(20)).unwrap();
    let report = monitor.wait(Duration::from_secs(3)).unwrap();
    assert_eq!(report.reason, PairError::ExitExited(Some(23)));
    assert_eq!(report.pair_state, PairState::Failed);
    assert_eq!(report.modeled_state, State::Failed);
    assert_eq!(report.remaining_children, (None, None));
    assert_eq!(monitor.wait(Duration::ZERO), Ok(report));
}

#[test]
fn background_monitor_cancellation_is_not_a_network_failure() {
    use veyra_engine::monitor::{MonitorError, PairMonitor};
    let cancel = AtomicBool::new(false);
    let mut pair = PairSupervisor::default();
    entry(&mut pair, "wait", Duration::from_secs(2), &cancel);
    let mut monitor = PairMonitor::start(pair, Duration::from_millis(20)).unwrap();
    assert_eq!(
        monitor.wait(Duration::ZERO),
        Err(MonitorError::WaitTimedOut)
    );
    assert_eq!(
        monitor.wait(Duration::from_secs(31)),
        Err(MonitorError::InvalidTimeout)
    );
    monitor.request_stop();
    let report = monitor.wait(Duration::from_secs(3)).unwrap();
    assert_eq!(report.reason, PairError::Cancelled);
    assert_eq!(report.pair_state, PairState::Stopped);
    assert_eq!(report.modeled_state, State::Disconnected);
    assert_eq!(report.remaining_children, (None, None));
}

#[test]
fn background_monitor_rejects_inactive_pair_and_invalid_intervals() {
    use veyra_engine::monitor::{MonitorError, PairMonitor};
    assert!(matches!(
        PairMonitor::start(PairSupervisor::default(), Duration::from_millis(20)),
        Err(MonitorError::Inactive)
    ));
    assert!(matches!(
        PairMonitor::start(PairSupervisor::default(), Duration::ZERO),
        Err(MonitorError::InvalidInterval)
    ));
}

#[test]
#[cfg(target_os = "linux")]
fn dropping_background_monitor_stops_and_reaps_its_direct_child() {
    use veyra_engine::monitor::PairMonitor;
    let cancel = AtomicBool::new(false);
    let mut pair = PairSupervisor::default();
    entry(&mut pair, "wait", Duration::from_secs(2), &cancel);
    let pid = pair.direct_child_ids().0.unwrap();
    let monitor = PairMonitor::start(pair, Duration::from_millis(20)).unwrap();
    drop(monitor);
    assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());
}
