//! Background polling for an already-started experimental direct-child pair.
//!
//! This does not launch or authenticate real engines, verify readiness, monitor
//! process trees or prevent network bypass. Callers cannot mutate the pair while
//! it is owned by this worker. It must not be used to expose a real proxy.

use crate::supervisor::{PairError, PairState, PairSupervisor};
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use veyra_domain::State;

const MIN_INTERVAL: Duration = Duration::from_millis(10);
const MAX_INTERVAL: Duration = Duration::from_millis(250);
const MAX_WAIT: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MonitorError {
    InvalidInterval,
    InvalidTimeout,
    Inactive,
    Spawn(io::ErrorKind),
    WaitTimedOut,
    WorkerUnavailable,
}

/// A terminal direct-child observation, not a real chain-health diagnosis.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MonitorReport {
    pub reason: PairError,
    pub pair_state: PairState,
    pub modeled_state: State,
    pub remaining_children: (Option<u32>, Option<u32>),
}

/// Owns a worker and the monitored pair. `Drop` requests shutdown and joins the
/// worker. Cancellation is observed within the interval plus child cleanup;
/// OS process operations can still delay shutdown under kernel failures.
pub struct PairMonitor {
    cancel: Arc<AtomicBool>,
    receiver: mpsc::Receiver<MonitorReport>,
    worker: Option<JoinHandle<()>>,
    report: Option<MonitorReport>,
}

impl PairMonitor {
    /// Start monitoring a pair that was prepared by the caller. This does not
    /// independently establish that either child is an engine or is ready.
    pub fn start(mut pair: PairSupervisor, interval: Duration) -> Result<Self, MonitorError> {
        if !(MIN_INTERVAL..=MAX_INTERVAL).contains(&interval) {
            return Err(MonitorError::InvalidInterval);
        }
        if !matches!(
            pair.state(),
            PairState::StartingEntry
                | PairState::EntryReady
                | PairState::StartingExit
                | PairState::ExitReady
                | PairState::VerifyingChain
        ) {
            return Err(MonitorError::Inactive);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let (sender, receiver) = mpsc::sync_channel(1);
        let worker = thread::Builder::new()
            .name("veyra-pair-monitor".into())
            .spawn(move || loop {
                match pair.poll(&worker_cancel) {
                    Ok(()) => thread::sleep(interval),
                    Err(reason) => {
                        let _ = sender.send(MonitorReport {
                            reason,
                            pair_state: pair.state(),
                            modeled_state: pair.modeled_state(),
                            remaining_children: pair.direct_child_ids(),
                        });
                        break;
                    }
                }
            })
            .map_err(|error| MonitorError::Spawn(error.kind()))?;
        Ok(Self {
            cancel,
            receiver,
            worker: Some(worker),
            report: None,
        })
    }

    /// Request shutdown; this never attributes the request as a network failure.
    pub fn request_stop(&self) {
        self.cancel.store(true, Ordering::Release);
    }

    /// Wait for the single terminal report. A timeout leaves the worker running.
    /// The last report is cached so repeated calls are idempotent.
    pub fn wait(&mut self, timeout: Duration) -> Result<MonitorReport, MonitorError> {
        if timeout > MAX_WAIT {
            return Err(MonitorError::InvalidTimeout);
        }
        if let Some(report) = self.report {
            return Ok(report);
        }
        match self.receiver.recv_timeout(timeout) {
            Ok(report) => {
                self.report = Some(report);
                Ok(report)
            }
            Err(mpsc::RecvTimeoutError::Timeout) => Err(MonitorError::WaitTimedOut),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(MonitorError::WorkerUnavailable),
        }
    }
}

impl Drop for PairMonitor {
    fn drop(&mut self) {
        self.request_stop();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
