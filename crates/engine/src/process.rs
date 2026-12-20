//! Direct-child lifecycle primitive; not an Aether/Xray supervisor.
//!
//! This module neither verifies binaries nor confines network access. It is not
//! suitable for tunnel supervision: readiness, process-tree ownership and crash
//! recovery are not implemented. The experimental Aether registration adapter
//! verifies its executable separately and only manages a direct child.
//! In particular, observing a live child is not proof of a working chain.

use std::ffi::OsString;
use std::io;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_millis(10);
const MAX_WAIT: Duration = Duration::from_secs(30);
const DROP_WAIT: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProcessError {
    InvalidProgram,
    InvalidTimeout,
    Cancelled,
    TimedOut,
    Io(io::ErrorKind),
}

impl std::fmt::Display for ProcessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidProgram => f.write_str("program must be an absolute regular file"),
            Self::InvalidTimeout => f.write_str("invalid process timeout"),
            Self::Cancelled => f.write_str("operation cancelled"),
            Self::TimedOut => f.write_str("process wait timed out"),
            Self::Io(kind) => write!(f, "process I/O error: {kind:?}"),
        }
    }
}

impl std::error::Error for ProcessError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChildState {
    Running,
    Exited { code: Option<i32> },
}

/// Owns one direct child. Standard output/error are discarded rather than
/// buffered or logged because core output can contain credentials.
///
/// `Drop` makes a bounded best-effort attempt to kill and reap the direct child.
/// It does not stop descendants or guarantee cleanup after parent crashes. It is
/// therefore not yet safe for production core supervision.
pub struct ManagedChild {
    child: Child,
}

impl ManagedChild {
    /// Spawn an absolute regular file without a shell. This is not integrity,
    /// path-ownership, executable-type or symlink verification. Arguments can be
    /// visible to other local processes and must not contain secrets.
    pub fn spawn(program: &Path, args: &[OsString]) -> Result<Self, ProcessError> {
        Self::spawn_with_env(program, args, &[])
    }

    /// Like `spawn`, with explicitly supplied environment overrides. This does
    /// not clear inherited variables, establish executable identity or constrain
    /// behavior. Values and arguments must be treated as potentially sensitive.
    pub fn spawn_with_env(
        program: &Path,
        args: &[OsString],
        env: &[(OsString, OsString)],
    ) -> Result<Self, ProcessError> {
        if !program.is_absolute() || !program.is_file() {
            return Err(ProcessError::InvalidProgram);
        }
        let child = Command::new(program)
            .args(args)
            .envs(env.iter().map(|(key, value)| (key, value)))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(io_error)?;
        Ok(Self { child })
    }

    /// Spawn with only the specified environment and working directory. This
    /// controls inherited settings, but does not authenticate the executable,
    /// manage descendants, or confer network protection.
    pub fn spawn_restricted(
        program: &Path,
        args: &[OsString],
        env: &[(OsString, OsString)],
        working_dir: &Path,
    ) -> Result<Self, ProcessError> {
        if !program.is_absolute()
            || !program.is_file()
            || !working_dir.is_absolute()
            || !working_dir.is_dir()
        {
            return Err(ProcessError::InvalidProgram);
        }
        let child = Command::new(program)
            .args(args)
            .env_clear()
            .envs(env.iter().map(|(key, value)| (key, value)))
            .current_dir(working_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(io_error)?;
        Ok(Self { child })
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn spawn_restricted_capture(
        program: &Path,
        args: &[OsString],
        env: &[(OsString, OsString)],
        working_dir: &Path,
        stdin: Stdio,
    ) -> Result<(Self, std::process::ChildStdout), ProcessError> {
        if !program.is_absolute()
            || !program.is_file()
            || !working_dir.is_absolute()
            || !working_dir.is_dir()
        {
            return Err(ProcessError::InvalidProgram);
        }
        let mut child = Command::new(program)
            .args(args)
            .env_clear()
            .envs(env.iter().map(|(key, value)| (key, value)))
            .current_dir(working_dir)
            .stdin(stdin)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(io_error)?;
        let stdout = child
            .stdout
            .take()
            .ok_or(ProcessError::Io(io::ErrorKind::BrokenPipe))?;
        Ok((Self { child }, stdout))
    }

    /// The OS identifier for diagnostic correlation, not proof of ownership
    /// after the process exits (PIDs can be reused).
    pub fn id(&self) -> u32 {
        self.child.id()
    }

    /// `try_wait` reaps the child on exit and observes exits during startup too.
    pub fn status(&mut self) -> Result<ChildState, ProcessError> {
        match self.child.try_wait().map_err(io_error)? {
            Some(status) => Ok(ChildState::Exited {
                code: status.code(),
            }),
            None => Ok(ChildState::Running),
        }
    }

    /// Wait for a direct-child exit with a bounded timeout and cancellation.
    /// Cancellation does not classify the child as failed or kill it; the owner
    /// remains responsible for calling `stop` or dropping this handle.
    pub fn wait_for_exit(
        &mut self,
        timeout: Duration,
        cancelled: &AtomicBool,
    ) -> Result<ChildState, ProcessError> {
        let deadline = deadline(timeout)?;
        loop {
            if cancelled.load(Ordering::Acquire) {
                return Err(ProcessError::Cancelled);
            }
            if let state @ ChildState::Exited { .. } = self.status()? {
                return Ok(state);
            }
            if Instant::now() >= deadline {
                return Err(ProcessError::TimedOut);
            }
            thread::sleep(deadline.saturating_duration_since(Instant::now()).min(POLL));
        }
    }

    /// Force-stop and reap the direct child, subject to the timeout. Repeated
    /// calls are idempotent. `Child::kill` is not graceful SIGTERM on Unix;
    /// process-group shutdown and crash cleanup are not implemented.
    pub fn stop(&mut self, timeout: Duration) -> Result<ChildState, ProcessError> {
        let deadline = deadline(timeout)?;
        if let state @ ChildState::Exited { .. } = self.status()? {
            return Ok(state);
        }
        if let Err(error) = self.child.kill() {
            // The child can exit between try_wait and kill.
            if let state @ ChildState::Exited { .. } = self.status()? {
                return Ok(state);
            }
            return Err(io_error(error));
        }
        loop {
            if let state @ ChildState::Exited { .. } = self.status()? {
                return Ok(state);
            }
            if Instant::now() >= deadline {
                return Err(ProcessError::TimedOut);
            }
            thread::sleep(deadline.saturating_duration_since(Instant::now()).min(POLL));
        }
    }
}

impl Drop for ManagedChild {
    fn drop(&mut self) {
        // Avoid unbounded waiting from a destructor. This cannot guarantee
        // reaping under all OS failures or after an abrupt parent termination.
        let _ = self.stop(DROP_WAIT);
    }
}

fn deadline(timeout: Duration) -> Result<Instant, ProcessError> {
    if timeout.is_zero() || timeout > MAX_WAIT {
        return Err(ProcessError::InvalidTimeout);
    }
    Ok(Instant::now() + timeout)
}

fn io_error(error: io::Error) -> ProcessError {
    ProcessError::Io(error.kind())
}
