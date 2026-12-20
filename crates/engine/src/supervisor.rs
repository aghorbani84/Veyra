//! Experimental caller-driven supervision of two **direct children**.
//!
//! This does not authenticate executables, validate configuration, own sockets,
//! verify readiness or monitor in the background. Readiness reports are caller
//! assertions. There is deliberately no transition to `Connected`: do not use
//! this module to start real cores or expose an unverified application proxy.
//! Dropping the owner kills only direct children on a best-effort basis; helpers,
//! abrupt parent death, graceful signals and process trees remain unaddressed.

use crate::process::{ChildState, ManagedChild, ProcessError};
use crate::{Controller, Event, Outcome};
use std::ffi::OsString;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use veyra_domain::State;

const MAX_START: Duration = Duration::from_secs(30);
const STOP_WAIT: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PairState {
    #[default]
    Stopped,
    StartingEntry,
    EntryReady,
    StartingExit,
    ExitReady,
    VerifyingChain,
    Degraded,
    Stopping,
    Failed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PairError {
    InvalidTransition,
    InvalidTimeout,
    Cancelled,
    StartTimeout,
    EntryExited(Option<i32>),
    ExitExited(Option<i32>),
    Process(ProcessError),
}

/// A serialized, caller-polled test foundation. No automatic monitoring or
/// recovery is performed; the owner must poll while either process is active.
#[derive(Default)]
pub struct PairSupervisor {
    state: PairState,
    entry: Option<ManagedChild>,
    exit: Option<ManagedChild>,
    deadline: Option<Instant>,
    controller: Controller,
}

impl PairSupervisor {
    pub fn state(&self) -> PairState {
        self.state
    }

    /// The existing high-level model remains in entry establishment: a caller
    /// assertion of readiness is not real entry traffic or chain evidence.
    pub fn modeled_state(&self) -> State {
        self.controller.state()
    }

    /// Diagnostics only: PIDs can be reused after exit and do not prove ownership.
    pub fn direct_child_ids(&self) -> (Option<u32>, Option<u32>) {
        (
            self.entry.as_ref().map(ManagedChild::id),
            self.exit.as_ref().map(ManagedChild::id),
        )
    }

    /// Launch only after the caller has checked its inputs. A regular absolute
    /// path is checked by `ManagedChild`; this does not verify a binary's origin.
    pub fn start_entry(
        &mut self,
        program: &Path,
        args: &[OsString],
        env: &[(OsString, OsString)],
        timeout: Duration,
        cancelled: &AtomicBool,
    ) -> Result<(), PairError> {
        if self.state != PairState::Stopped {
            return Err(PairError::InvalidTransition);
        }
        let deadline = start_deadline(timeout)?;
        if cancelled.load(Ordering::Acquire) {
            return Err(PairError::Cancelled);
        }
        let child = ManagedChild::spawn_with_env(program, args, env).map_err(PairError::Process)?;
        self.entry = Some(child);
        self.deadline = Some(deadline);
        self.state = PairState::StartingEntry;
        if self.controller.connect() != Outcome::Applied {
            return self.fail(PairError::InvalidTransition);
        }
        let generation = self.controller.generation();
        if self.controller.apply(generation, Event::Prepared) != Outcome::Applied {
            return self.fail(PairError::InvalidTransition);
        }
        self.poll(cancelled)
    }

    /// A caller assertion for experiments. A listening port alone is not proof
    /// of process identity, tunnel readiness, or data-plane readiness.
    pub fn observe_entry_ready(&mut self, cancelled: &AtomicBool) -> Result<(), PairError> {
        self.poll(cancelled)?;
        if self.state != PairState::StartingEntry {
            return Err(PairError::InvalidTransition);
        }
        self.state = PairState::EntryReady;
        self.deadline = None;
        Ok(())
    }

    pub fn start_exit(
        &mut self,
        program: &Path,
        args: &[OsString],
        env: &[(OsString, OsString)],
        timeout: Duration,
        cancelled: &AtomicBool,
    ) -> Result<(), PairError> {
        self.poll(cancelled)?;
        if self.state != PairState::EntryReady {
            return Err(PairError::InvalidTransition);
        }
        let deadline = start_deadline(timeout)?;
        match ManagedChild::spawn_with_env(program, args, env) {
            Ok(child) => self.exit = Some(child),
            Err(error) => return self.fail(PairError::Process(error)),
        }
        self.deadline = Some(deadline);
        self.state = PairState::StartingExit;
        self.poll(cancelled)
    }

    /// This is not verification. The state records a caller's observation only.
    pub fn observe_exit_ready(&mut self, cancelled: &AtomicBool) -> Result<(), PairError> {
        self.poll(cancelled)?;
        if self.state != PairState::StartingExit {
            return Err(PairError::InvalidTransition);
        }
        self.state = PairState::ExitReady;
        self.deadline = None;
        Ok(())
    }

    pub fn begin_verification(&mut self, cancelled: &AtomicBool) -> Result<(), PairError> {
        self.poll(cancelled)?;
        if self.state != PairState::ExitReady {
            return Err(PairError::InvalidTransition);
        }
        self.state = PairState::VerifyingChain;
        Ok(())
    }

    /// Check process exits, startup deadline and cancellation. This method must
    /// be called frequently by the owner; nothing monitors between calls.
    pub fn poll(&mut self, cancelled: &AtomicBool) -> Result<(), PairError> {
        if cancelled.load(Ordering::Acquire) {
            self.stop()?;
            return Err(PairError::Cancelled);
        }
        if let Some(child) = &mut self.entry {
            match child.status() {
                Ok(ChildState::Exited { code }) => return self.fail(PairError::EntryExited(code)),
                Err(error) => return self.fail(PairError::Process(error)),
                _ => {}
            }
        }
        if let Some(child) = &mut self.exit {
            match child.status() {
                Ok(ChildState::Exited { code }) => return self.fail(PairError::ExitExited(code)),
                Err(error) => return self.fail(PairError::Process(error)),
                _ => {}
            }
        }
        if self
            .deadline
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            return self.fail(PairError::StartTimeout);
        }
        Ok(())
    }

    /// Stop the dependent exit before the entry. Cancellation must never skip
    /// cleanup; each direct-child force-stop has its own bounded deadline.
    pub fn stop(&mut self) -> Result<(), PairError> {
        self.state = PairState::Stopping;
        let _ = self.controller.disconnect();
        let result = self.stop_direct();
        if result.is_ok() {
            let generation = self.controller.generation();
            let _ = self.controller.apply(generation, Event::CleanupComplete);
            self.state = PairState::Stopped;
        } else {
            self.state = PairState::Failed;
        }
        result
    }

    fn stop_direct(&mut self) -> Result<(), PairError> {
        self.deadline = None;
        let exit = stop_one(&mut self.exit);
        let entry = stop_one(&mut self.entry);
        exit.and(entry).map_err(PairError::Process)
    }

    fn fail(&mut self, cause: PairError) -> Result<(), PairError> {
        self.state = PairState::Degraded;
        let generation = self.controller.generation();
        let _ = self.controller.apply(generation, Event::CoreDied);
        let cleanup = self.stop_direct();
        self.state = PairState::Failed;
        cleanup?;
        Err(cause)
    }
}

impl Drop for PairSupervisor {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

fn stop_one(child: &mut Option<ManagedChild>) -> Result<(), ProcessError> {
    if let Some(managed) = child {
        managed.stop(STOP_WAIT)?;
    }
    *child = None;
    Ok(())
}

fn start_deadline(timeout: Duration) -> Result<Instant, PairError> {
    if timeout.is_zero() || timeout > MAX_START {
        return Err(PairError::InvalidTimeout);
    }
    Ok(Instant::now() + timeout)
}
