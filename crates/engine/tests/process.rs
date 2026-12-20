use std::ffi::OsString;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use veyra_engine::process::{ChildState, ManagedChild, ProcessError};

// The fixture dispatch is a normal no-op test in the parent. Only a child
// explicitly launched with this environment executes a fixture mode.
#[test]
fn fixture_dispatch() {
    match std::env::var("VEYRA_TEST_FIXTURE").as_deref() {
        Ok("wait") => std::thread::sleep(Duration::from_secs(5)),
        Ok("exit") => std::process::exit(23),
        Ok("restricted-outer") => {
            let program = std::env::current_exe().unwrap();
            let args = ["--exact", "fixture_dispatch", "--nocapture"].map(OsString::from);
            let env = [(
                OsString::from("VEYRA_TEST_FIXTURE"),
                OsString::from("restricted-inner"),
            )];
            let dir = std::env::temp_dir();
            let mut child = ManagedChild::spawn_restricted(&program, &args, &env, &dir).unwrap();
            assert_eq!(
                child
                    .wait_for_exit(Duration::from_secs(3), &AtomicBool::new(false))
                    .unwrap(),
                ChildState::Exited { code: Some(0) }
            );
        }
        Ok("restricted-inner") => {
            assert!(std::env::var_os("AETHER_ROUTE_DIRECT").is_none());
            assert_eq!(std::env::current_dir().unwrap(), std::env::temp_dir());
        }
        Ok("noisy") => {
            let output = [b'x'; 8192];
            for _ in 0..256 {
                std::io::stdout().write_all(&output).unwrap();
                std::io::stderr().write_all(&output).unwrap();
            }
        }
        _ => {}
    }
}

fn fixture(name: &str) -> ManagedChild {
    let program = std::env::current_exe().unwrap();
    let args = ["--exact", "fixture_dispatch", "--nocapture"]
        .into_iter()
        .map(OsString::from)
        .collect::<Vec<_>>();
    let env = [(OsString::from("VEYRA_TEST_FIXTURE"), OsString::from(name))];
    ManagedChild::spawn_with_env(&program, &args, &env).unwrap()
}

#[test]
fn invalid_program_is_rejected_without_spawn() {
    assert!(matches!(
        ManagedChild::spawn(Path::new("relative"), &[]),
        Err(ProcessError::InvalidProgram)
    ));
    assert!(matches!(
        ManagedChild::spawn(Path::new("/"), &[]),
        Err(ProcessError::InvalidProgram)
    ));
}

#[test]
fn detects_early_exit_and_reaps_child() {
    let mut child = fixture("exit");
    let state = child
        .wait_for_exit(Duration::from_secs(3), &AtomicBool::new(false))
        .unwrap();
    assert_eq!(state, ChildState::Exited { code: Some(23) });
    assert_eq!(child.status().unwrap(), state);
    assert_eq!(child.stop(Duration::from_secs(1)).unwrap(), state);
}

#[test]
fn cancellation_is_not_a_child_failure_and_stop_is_idempotent() {
    let mut child = fixture("wait");
    assert_eq!(
        child.wait_for_exit(Duration::from_secs(1), &AtomicBool::new(true)),
        Err(ProcessError::Cancelled)
    );
    assert_eq!(child.status(), Ok(ChildState::Running));
    let stopped = child.stop(Duration::from_secs(2)).unwrap();
    assert!(matches!(stopped, ChildState::Exited { .. }));
    assert_eq!(child.stop(Duration::from_secs(1)).unwrap(), stopped);
}

#[test]
fn wait_timeout_is_bounded_and_does_not_discard_the_child() {
    let mut child = fixture("wait");
    let started = Instant::now();
    assert_eq!(
        child.wait_for_exit(Duration::from_millis(100), &AtomicBool::new(false)),
        Err(ProcessError::TimedOut)
    );
    assert!(started.elapsed() < Duration::from_secs(2));
    assert_eq!(child.status(), Ok(ChildState::Running));
    child.stop(Duration::from_secs(2)).unwrap();
}

#[test]
fn output_does_not_fill_a_pipe_or_accumulate_in_memory() {
    let mut child = fixture("noisy");
    assert_eq!(
        child
            .wait_for_exit(Duration::from_secs(3), &AtomicBool::new(false))
            .unwrap(),
        ChildState::Exited { code: Some(0) }
    );
}

#[test]
fn timeout_inputs_are_bounded() {
    let mut child = fixture("wait");
    assert_eq!(
        child.stop(Duration::ZERO),
        Err(ProcessError::InvalidTimeout)
    );
    assert_eq!(
        child.wait_for_exit(Duration::from_secs(31), &AtomicBool::new(false)),
        Err(ProcessError::InvalidTimeout)
    );
    child.stop(Duration::from_secs(2)).unwrap();
}

#[test]
fn cancellation_during_wait_returns_without_calling_it_a_crash() {
    let mut child = fixture("wait");
    let flag = Arc::new(AtomicBool::new(false));
    let other = flag.clone();
    let cancellation = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        other.store(true, Ordering::Release);
    });
    assert_eq!(
        child.wait_for_exit(Duration::from_secs(2), &flag),
        Err(ProcessError::Cancelled)
    );
    cancellation.join().unwrap();
    assert_eq!(child.status(), Ok(ChildState::Running));
    child.stop(Duration::from_secs(2)).unwrap();
}

#[test]
#[cfg(target_os = "linux")]
fn dropping_a_live_direct_child_kills_and_reaps_in_normal_case() {
    let child = fixture("wait");
    let id = child.id();
    drop(child);
    assert!(!Path::new(&format!("/proc/{id}")).exists());
}

#[test]
#[cfg(target_os = "linux")]
fn restricted_child_does_not_inherit_engine_environment() {
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "fixture_dispatch", "--nocapture"])
        .env("VEYRA_TEST_FIXTURE", "restricted-outer")
        .env("AETHER_ROUTE_DIRECT", "enabled")
        .output()
        .unwrap();
    assert!(output.status.success(), "nested fixture failed");
}
