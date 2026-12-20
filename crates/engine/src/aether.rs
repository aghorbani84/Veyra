//! Linux-only Aether v2.5.0 identity registration, not tunnel supervision.
//!
//! This explicit operation contacts the upstream WARP registration service and
//! persists an identity in a newly created private directory. It never starts a
//! SOCKS listener or marks Veyra connected. It only accepts the exact binary
//! extracted from the published Linux x86_64 v2.5.0 archive. The archive hash
//! was checked against upstream release metadata, but no signature was verified.
//! Same-user attacks, parent-directory races, descendants and parent-crash
//! cleanup are not prevented. This module does not start an Aether tunnel.

use crate::process::{ChildState, ManagedChild, ProcessError};
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// SHA-256 measured from the official Linux x86_64 archive after matching the
/// upstream release checksum. This is not a verified publisher signature.
pub const AETHER_V250_LINUX_X86_64_SHA256: &str =
    "8b366350973bcc69608cd3fa784cf49e720b11b256b39a7a7e48734afadda968";
const MAX_BINARY: u64 = 128 * 1024 * 1024;
const MAX_TIMEOUT: Duration = Duration::from_secs(120);
const WAIT_SLICE: Duration = Duration::from_millis(250);
const STOP_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RegistrationError {
    UnsupportedArchitecture,
    InvalidPath,
    InvalidTimeout,
    DirectoryExists,
    UnverifiedBinary,
    HashToolUnavailable,
    VersionMismatch,
    OutputUnavailable,
    Cancelled,
    TimedOut,
    EngineExited(Option<i32>),
    IdentityMissingOrInsecure,
    Process(ProcessError),
    Io(io::ErrorKind),
}

/// Register one MASQUE identity using Aether's `--register masque` mode.
/// The destination directory must not already exist; it is created mode 0700.
/// The identity is stored at `identity.toml`, with no secret in process output
/// or this function's return value. On failure the directory is left in place
/// for explicit user inspection/removal, rather than deleting user files.
/// This does not establish a tunnel or chain. `timeout` is at most 120 seconds.
pub fn register_identity(
    binary: &Path,
    new_dir: &Path,
    timeout: Duration,
    cancelled: &AtomicBool,
) -> Result<(), RegistrationError> {
    if !cfg!(target_arch = "x86_64") {
        return Err(RegistrationError::UnsupportedArchitecture);
    }
    register_with_digest(
        binary,
        new_dir,
        timeout,
        cancelled,
        AETHER_V250_LINUX_X86_64_SHA256,
    )
}

fn register_with_digest(
    binary: &Path,
    new_dir: &Path,
    timeout: Duration,
    cancelled: &AtomicBool,
    expected_sha256: &str,
) -> Result<(), RegistrationError> {
    if !binary.is_absolute() || !new_dir.is_absolute() || new_dir.file_name().is_none() {
        return Err(RegistrationError::InvalidPath);
    }
    if timeout.is_zero() || timeout > MAX_TIMEOUT {
        return Err(RegistrationError::InvalidTimeout);
    }
    if cancelled.load(Ordering::Acquire) {
        return Err(RegistrationError::Cancelled);
    }
    let deadline = Instant::now() + timeout;
    let source = open_engine_binary(binary)?;
    fs::DirBuilder::new()
        .mode(0o700)
        .create(new_dir)
        .map_err(|error| {
            if error.kind() == io::ErrorKind::AlreadyExists {
                RegistrationError::DirectoryExists
            } else {
                io_error(error)
            }
        })?;
    let private_dir = fs::symlink_metadata(new_dir).map_err(io_error)?;
    if !private_dir.is_dir() || private_dir.permissions().mode() & 0o077 != 0 {
        return Err(RegistrationError::InvalidPath);
    }
    let staged = stage_engine_binary(
        source,
        new_dir.join(".aether-verified-executable"),
        expected_sha256,
        deadline,
        cancelled,
    )?;
    let env = vec![
        (OsString::from("HOME"), new_dir.as_os_str().to_owned()),
        (OsString::from("PATH"), OsString::from("/usr/bin:/bin")),
    ];
    let version = capture_bounded(
        &staged.0,
        &[OsString::from("--version")],
        &env,
        new_dir,
        Stdio::null(),
        deadline,
        cancelled,
    )?;
    if version != b"aether 2.5.0\n" {
        return Err(RegistrationError::VersionMismatch);
    }
    let identity = new_dir.join("identity.toml");
    let base = new_dir.join("base.toml");
    let args = vec![
        OsString::from("--register"),
        OsString::from("masque"),
        OsString::from("--masque-config"),
        identity.as_os_str().to_owned(),
        OsString::from("--config"),
        base.as_os_str().to_owned(),
    ];
    if cancelled.load(Ordering::Acquire) {
        return Err(RegistrationError::Cancelled);
    }
    if Instant::now() >= deadline {
        return Err(RegistrationError::TimedOut);
    }
    let mut child = ManagedChild::spawn_restricted(&staged.0, &args, &env, new_dir)
        .map_err(RegistrationError::Process)?;
    wait_child(&mut child, deadline, cancelled)?;
    let metadata =
        fs::symlink_metadata(identity).map_err(|_| RegistrationError::IdentityMissingOrInsecure)?;
    if !metadata.file_type().is_file()
        || metadata.len() == 0
        || metadata.len() > 65_536
        || metadata.permissions().mode() & 0o077 != 0
    {
        return Err(RegistrationError::IdentityMissingOrInsecure);
    }
    Ok(())
}

/// Open a regular executable source without following the final symlink.
pub(crate) fn open_engine_binary(binary: &Path) -> Result<File, RegistrationError> {
    const O_NONBLOCK: i32 = 0x800;
    const O_NOFOLLOW: i32 = 0x20000;
    let source = OpenOptions::new()
        .read(true)
        .custom_flags(O_NONBLOCK | O_NOFOLLOW)
        .open(binary)
        .map_err(io_error)?;
    let metadata = source.metadata().map_err(io_error)?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAX_BINARY {
        return Err(RegistrationError::InvalidPath);
    }
    Ok(source)
}

/// Stage a previously opened binary into a private directory and verify the copy.
pub(crate) fn stage_engine_binary(
    source: File,
    staged_path: PathBuf,
    expected_sha256: &str,
    deadline: Instant,
    cancelled: &AtomicBool,
) -> Result<Staged, RegistrationError> {
    let mut staged_file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o700)
        .open(&staged_path)
        .map_err(io_error)?;
    let staged = Staged(staged_path);
    let mut source = source.take(MAX_BINARY + 1);
    let mut copied = 0_u64;
    let mut buffer = [0_u8; 65_536];
    loop {
        check_budget(deadline, cancelled)?;
        let count = source.read(&mut buffer).map_err(io_error)?;
        if count == 0 {
            break;
        }
        copied += count as u64;
        if copied > MAX_BINARY {
            return Err(RegistrationError::UnverifiedBinary);
        }
        staged_file.write_all(&buffer[..count]).map_err(io_error)?;
    }
    if copied == 0 {
        return Err(RegistrationError::UnverifiedBinary);
    }
    drop(staged_file);
    let dir = staged.0.parent().ok_or(RegistrationError::InvalidPath)?;
    verify_digest(&staged.0, expected_sha256, dir, deadline, cancelled)?;
    Ok(staged)
}

pub(crate) fn wait_child(
    child: &mut ManagedChild,
    deadline: Instant,
    cancel: &AtomicBool,
) -> Result<(), RegistrationError> {
    loop {
        if cancel.load(Ordering::Acquire) {
            child
                .stop(STOP_TIMEOUT)
                .map_err(RegistrationError::Process)?;
            return Err(RegistrationError::Cancelled);
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            child
                .stop(STOP_TIMEOUT)
                .map_err(RegistrationError::Process)?;
            return Err(RegistrationError::TimedOut);
        }
        match child.wait_for_exit(remaining.min(WAIT_SLICE), cancel) {
            Ok(ChildState::Exited { code: Some(0) }) => return Ok(()),
            Ok(ChildState::Exited { code }) => return Err(RegistrationError::EngineExited(code)),
            Ok(ChildState::Running) => continue,
            Err(ProcessError::TimedOut) => continue,
            Err(ProcessError::Cancelled) => {
                child
                    .stop(STOP_TIMEOUT)
                    .map_err(RegistrationError::Process)?;
                return Err(RegistrationError::Cancelled);
            }
            Err(error) => return Err(RegistrationError::Process(error)),
        }
    }
}

pub(crate) fn check_budget(
    deadline: Instant,
    cancelled: &AtomicBool,
) -> Result<(), RegistrationError> {
    if cancelled.load(Ordering::Acquire) {
        return Err(RegistrationError::Cancelled);
    }
    if Instant::now() >= deadline {
        return Err(RegistrationError::TimedOut);
    }
    Ok(())
}

fn verify_digest(
    path: &Path,
    expected: &str,
    dir: &Path,
    deadline: Instant,
    cancel: &AtomicBool,
) -> Result<(), RegistrationError> {
    let file = File::open(path).map_err(io_error)?;
    let output = capture_bounded(
        Path::new("/usr/bin/sha256sum"),
        &[OsString::from("-")],
        &[],
        dir,
        Stdio::from(file),
        deadline,
        cancel,
    )?;
    let output =
        std::str::from_utf8(&output).map_err(|_| RegistrationError::HashToolUnavailable)?;
    if output.split_whitespace().next() != Some(expected) {
        return Err(RegistrationError::UnverifiedBinary);
    }
    Ok(())
}

pub(crate) fn capture_bounded(
    program: &Path,
    args: &[OsString],
    env: &[(OsString, OsString)],
    dir: &Path,
    stdin: Stdio,
    deadline: Instant,
    cancel: &AtomicBool,
) -> Result<Vec<u8>, RegistrationError> {
    check_budget(deadline, cancel)?;
    let (mut child, mut stdout) =
        ManagedChild::spawn_restricted_capture(program, args, env, dir, stdin)
            .map_err(RegistrationError::Process)?;
    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut output = Vec::new();
        let mut buffer = [0_u8; 512];
        let mut overflow = false;
        loop {
            match stdout.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => {
                    let available = 256_usize.saturating_sub(output.len());
                    output.extend_from_slice(&buffer[..n.min(available)]);
                    overflow |= n > available;
                }
                Err(_) => {
                    overflow = true;
                    break;
                }
            }
        }
        let _ = tx.send((output, overflow));
    });
    wait_child(&mut child, deadline, cancel)?;
    let remaining = deadline
        .saturating_duration_since(Instant::now())
        .min(Duration::from_secs(1));
    let (output, overflow) = rx
        .recv_timeout(remaining)
        .map_err(|_| RegistrationError::OutputUnavailable)?;
    if overflow {
        return Err(RegistrationError::OutputUnavailable);
    }
    Ok(output)
}

pub(crate) struct Staged(pub(crate) PathBuf);
impl Drop for Staged {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn io_error(error: io::Error) -> RegistrationError {
    RegistrationError::Io(error.kind())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;
    use std::sync::atomic::AtomicU64;
    use std::sync::Arc;

    static NEXT: AtomicU64 = AtomicU64::new(0);
    struct FixtureDir(PathBuf);
    impl FixtureDir {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "veyra-aether-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
            Self(path)
        }
        fn script(&self, body: &str) -> (PathBuf, String) {
            let path = self.0.join("fixture");
            fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
            let output = Command::new("/usr/bin/sha256sum")
                .arg(&path)
                .output()
                .unwrap();
            let hash = String::from_utf8(output.stdout)
                .unwrap()
                .split_whitespace()
                .next()
                .unwrap()
                .to_string();
            (path, hash)
        }
    }
    impl Drop for FixtureDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const VERSION: &str = "if [ \"$1\" = --version ]; then printf 'aether 2.5.0\\n'; exit 0; fi";

    #[test]
    fn registers_only_in_new_private_directory_with_cleared_environment() {
        let temp = FixtureDir::new();
        let (binary, hash) = temp.script(&format!("{VERSION}\n[ \"$1\" = --register ] && [ \"$2\" = masque ] && [ \"$3\" = --masque-config ] || exit 9\n[ -z \"${{AETHER_ROUTE_DIRECT+x}}\" ] || exit 8\numask 077\nprintf fixture > \"$4\"\nprintf secret-to-discard\n"));
        let dir = temp.0.join("new");
        assert_eq!(
            register_with_digest(
                &binary,
                &dir,
                Duration::from_secs(3),
                &AtomicBool::new(false),
                &hash
            ),
            Ok(())
        );
        assert_eq!(fs::read(dir.join("identity.toml")).unwrap(), b"fixture");
        assert_eq!(fs::metadata(&dir).unwrap().permissions().mode() & 0o077, 0);
        assert_eq!(
            fs::metadata(dir.join("identity.toml"))
                .unwrap()
                .permissions()
                .mode()
                & 0o077,
            0
        );
        assert!(!dir.join(".aether-verified-executable").exists());
        assert_eq!(
            register_with_digest(
                &binary,
                &dir,
                Duration::from_secs(3),
                &AtomicBool::new(false),
                &hash
            ),
            Err(RegistrationError::DirectoryExists)
        );
        assert_eq!(fs::read(dir.join("identity.toml")).unwrap(), b"fixture");
    }

    #[test]
    fn incorrect_digest_never_executes_the_candidate() {
        let temp = FixtureDir::new();
        let (binary, _) = temp.script("touch \"$HOME/executed\"");
        let dir = temp.0.join("new");
        assert_eq!(
            register_with_digest(
                &binary,
                &dir,
                Duration::from_secs(3),
                &AtomicBool::new(false),
                &"0".repeat(64)
            ),
            Err(RegistrationError::UnverifiedBinary)
        );
        assert!(!dir.join("executed").exists());
        assert!(!dir.join(".aether-verified-executable").exists());
    }

    #[test]
    fn wrong_version_and_insecure_identity_are_rejected() {
        let temp = FixtureDir::new();
        let (binary, hash) =
            temp.script("if [ \"$1\" = --version ]; then printf 'aether 9.9\\n'; fi");
        assert_eq!(
            register_with_digest(
                &binary,
                &temp.0.join("wrong-version"),
                Duration::from_secs(3),
                &AtomicBool::new(false),
                &hash
            ),
            Err(RegistrationError::VersionMismatch)
        );
        let temp = FixtureDir::new();
        let (binary, hash) = temp.script(&format!("{VERSION}\numask 000\nprintf fixture > \"$4\""));
        assert_eq!(
            register_with_digest(
                &binary,
                &temp.0.join("insecure"),
                Duration::from_secs(3),
                &AtomicBool::new(false),
                &hash
            ),
            Err(RegistrationError::IdentityMissingOrInsecure)
        );
    }

    #[test]
    fn cancellation_and_timeout_stop_the_direct_child() {
        let temp = FixtureDir::new();
        let (binary, hash) = temp.script(&format!("{VERSION}\nexec /usr/bin/sleep 30"));
        let start = Instant::now();
        assert_eq!(
            register_with_digest(
                &binary,
                &temp.0.join("timeout"),
                Duration::from_millis(200),
                &AtomicBool::new(false),
                &hash
            ),
            Err(RegistrationError::TimedOut)
        );
        assert!(start.elapsed() < Duration::from_secs(3));
        let cancel = Arc::new(AtomicBool::new(false));
        let signal = Arc::clone(&cancel);
        let task = thread::spawn(move || {
            thread::sleep(Duration::from_millis(150));
            signal.store(true, Ordering::Release);
        });
        assert_eq!(
            register_with_digest(
                &binary,
                &temp.0.join("cancel"),
                Duration::from_secs(3),
                &cancel,
                &hash
            ),
            Err(RegistrationError::Cancelled)
        );
        task.join().unwrap();
    }

    #[test]
    fn child_failure_missing_identity_and_symlink_identity_are_rejected() {
        let temp = FixtureDir::new();
        let (binary, hash) = temp.script(&format!("{VERSION}\nexit 7"));
        assert_eq!(
            register_with_digest(
                &binary,
                &temp.0.join("failure"),
                Duration::from_secs(3),
                &AtomicBool::new(false),
                &hash
            ),
            Err(RegistrationError::EngineExited(Some(7)))
        );
        let temp = FixtureDir::new();
        let (binary, hash) = temp.script(VERSION);
        assert_eq!(
            register_with_digest(
                &binary,
                &temp.0.join("missing"),
                Duration::from_secs(3),
                &AtomicBool::new(false),
                &hash
            ),
            Err(RegistrationError::IdentityMissingOrInsecure)
        );
        let temp = FixtureDir::new();
        let (binary, hash) = temp.script(&format!("{VERSION}\nln -s /etc/passwd \"$4\""));
        assert_eq!(
            register_with_digest(
                &binary,
                &temp.0.join("link"),
                Duration::from_secs(3),
                &AtomicBool::new(false),
                &hash
            ),
            Err(RegistrationError::IdentityMissingOrInsecure)
        );
    }

    #[test]
    fn excessive_version_output_is_rejected() {
        let temp = FixtureDir::new();
        let (binary, hash) =
            temp.script("if [ \"$1\" = --version ]; then head -c 100000 /dev/zero; fi");
        assert_eq!(
            register_with_digest(
                &binary,
                &temp.0.join("overflow"),
                Duration::from_secs(3),
                &AtomicBool::new(false),
                &hash
            ),
            Err(RegistrationError::OutputUnavailable)
        );
    }

    #[test]
    fn refuses_symlink_binary_and_invalid_inputs() {
        let temp = FixtureDir::new();
        let (binary, hash) = temp.script(VERSION);
        let link = temp.0.join("link");
        std::os::unix::fs::symlink(binary, &link).unwrap();
        assert!(matches!(
            register_with_digest(
                &link,
                &temp.0.join("symlink"),
                Duration::from_secs(1),
                &AtomicBool::new(false),
                &hash
            ),
            Err(RegistrationError::Io(_))
        ));
        assert_eq!(
            register_with_digest(
                Path::new("relative"),
                &temp.0.join("relative"),
                Duration::from_secs(1),
                &AtomicBool::new(false),
                &hash
            ),
            Err(RegistrationError::InvalidPath)
        );
        assert_eq!(
            register_with_digest(
                &link,
                &temp.0.join("invalid-time"),
                Duration::ZERO,
                &AtomicBool::new(false),
                &hash
            ),
            Err(RegistrationError::InvalidTimeout)
        );
    }
}
