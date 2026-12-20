//! Narrow Xray v26.11.9 configuration validation on Linux x86_64.
//!
//! Only the existing non-secret profile format is accepted. Parser success is
//! not process, transport, chain or egress readiness. No listener is started.
use crate::aether::{
    capture_bounded, check_budget, open_engine_binary, stage_engine_binary, wait_child,
    RegistrationError,
};
use crate::process::ManagedChild;
use crate::profile::Profile;
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// SHA-256 of the Xray Linux executable from the checksum-matching official
/// v26.11.9 archive. The upstream archive checksum is not a signature.
pub const XRAY_V26119_LINUX_X86_64_SHA256: &str =
    "e87bce586acdb9136aa5b1f1d9c8db9f1ea1d145b6d86368c7f6f662f9f6a66d";
static NEXT: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ValidationError {
    UnsupportedArchitecture,
    InvalidInput,
    ScratchUnavailable,
    Engine(RegistrationError),
    VersionMismatch,
    ConfigurationRejected(Option<i32>),
    Io(io::ErrorKind),
}

/// Stage and verify the exact Xray binary, then run its `run -test` parser
/// against the renderer output. Does not accept arbitrary JSON or credentials.
/// Temporary files are removed best-effort; same-user attacks, hostile temporary
/// directory parents and cleanup after a crash are not prevented. Cancellation
/// and timeout cover process polling, not uninterruptible filesystem operations.
pub fn validate_profile(
    binary: &Path,
    profile: Profile,
    timeout: Duration,
    cancel: &AtomicBool,
) -> Result<(), ValidationError> {
    if !cfg!(target_arch = "x86_64") {
        return Err(ValidationError::UnsupportedArchitecture);
    }
    validate_with_digest(
        binary,
        profile,
        timeout,
        cancel,
        XRAY_V26119_LINUX_X86_64_SHA256,
    )
}

fn validate_with_digest(
    binary: &Path,
    profile: Profile,
    timeout: Duration,
    cancel: &AtomicBool,
    expected: &str,
) -> Result<(), ValidationError> {
    if !binary.is_absolute() || timeout.is_zero() || timeout > Duration::from_secs(30) {
        return Err(ValidationError::InvalidInput);
    }
    if cancel.load(Ordering::Acquire) {
        return Err(ValidationError::Engine(RegistrationError::Cancelled));
    }
    let config = profile
        .chain()
        .render_unverified()
        .map_err(|_| ValidationError::InvalidInput)?;
    let deadline = Instant::now() + timeout;
    let source = open_engine_binary(binary).map_err(ValidationError::Engine)?;
    let scratch = Scratch::create()?;
    let staged = stage_engine_binary(source, scratch.0.join("xray"), expected, deadline, cancel)
        .map_err(ValidationError::Engine)?;
    let env = [(OsString::from("HOME"), scratch.0.as_os_str().to_owned())];
    let version = capture_bounded(
        &staged.0,
        &[OsString::from("version")],
        &env,
        &scratch.0,
        Stdio::null(),
        deadline,
        cancel,
    )
    .map_err(ValidationError::Engine)?;
    if !version.starts_with(b"Xray 26.11.9 ") {
        return Err(ValidationError::VersionMismatch);
    }
    let config_path = scratch.0.join("config.json");
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&config_path)
        .map_err(|e| ValidationError::Io(e.kind()))?;
    file.write_all(config.as_bytes())
        .map_err(|e| ValidationError::Io(e.kind()))?;
    drop(file);
    let args = [
        OsString::from("run"),
        OsString::from("-test"),
        OsString::from("-c"),
        config_path.into_os_string(),
    ];
    check_budget(deadline, cancel).map_err(ValidationError::Engine)?;
    let mut child = ManagedChild::spawn_restricted(&staged.0, &args, &env, &scratch.0)
        .map_err(|e| ValidationError::Engine(RegistrationError::Process(e)))?;
    match wait_child(&mut child, deadline, cancel) {
        Ok(()) => Ok(()),
        Err(RegistrationError::EngineExited(code)) => {
            Err(ValidationError::ConfigurationRejected(code))
        }
        Err(e) => Err(ValidationError::Engine(e)),
    }
}

struct Scratch(PathBuf);
impl Scratch {
    fn create() -> Result<Self, ValidationError> {
        let root = std::env::temp_dir();
        if !root.is_absolute() {
            return Err(ValidationError::ScratchUnavailable);
        }
        for _ in 0..16 {
            let dir = root.join(format!(
                "veyra-xray-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::DirBuilder::new().mode(0o700).create(&dir) {
                Ok(()) => {
                    let guard = Self(dir);
                    let metadata = fs::symlink_metadata(&guard.0)
                        .map_err(|e| ValidationError::Io(e.kind()))?;
                    if !metadata.is_dir() || metadata.permissions().mode() & 0o077 != 0 {
                        return Err(ValidationError::ScratchUnavailable);
                    }
                    return Ok(guard);
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(ValidationError::Io(e.kind())),
            }
        }
        Err(ValidationError::ScratchUnavailable)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.0.join("config.json"));
        let _ = fs::remove_dir(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;
    use std::sync::Arc;
    use std::thread;

    const PROFILE: &[u8] =
        b"version=1\napp_port=19080\nentry_port=19081\nexit_ipv4=8.8.8.8\nexit_port=19082\n";
    struct Fixture(PathBuf);
    impl Fixture {
        fn new(body: &str) -> (Self, String) {
            let dir = std::env::temp_dir().join(format!(
                "veyra-xray-fixture-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
            let path = dir.join("fixture");
            fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
            let output = Command::new("/usr/bin/sha256sum")
                .arg(&path)
                .output()
                .unwrap();
            let digest = String::from_utf8(output.stdout)
                .unwrap()
                .split_whitespace()
                .next()
                .unwrap()
                .to_owned();
            (Self(dir), digest)
        }
        fn binary(&self) -> PathBuf {
            self.0.join("fixture")
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_file(self.binary());
            let _ = fs::remove_dir(&self.0);
        }
    }
    fn profile() -> Profile {
        Profile::parse(PROFILE).unwrap()
    }
    const VERSION: &str =
        "if [ \"$1\" = version ]; then printf 'Xray 26.11.9 fixture\\n'; exit 0; fi";

    #[test]
    fn validates_rendered_profile_with_restricted_temporary_file() {
        let (f, digest) = Fixture::new(&format!("{VERSION}\n[ \"$1\" = run ] && [ \"$2\" = -test ] && [ \"$3\" = -c ] || exit 7\n[ -z \"${{AETHER_ROUTE_DIRECT+x}}\" ] || exit 8\n[ \"$(stat -c %a \"$4\")\" = 600 ] || exit 9\ngrep -q dialerProxy \"$4\" || exit 10\n"));
        assert_eq!(
            validate_with_digest(
                &f.binary(),
                profile(),
                Duration::from_secs(3),
                &AtomicBool::new(false),
                &digest
            ),
            Ok(())
        );
    }

    #[test]
    fn rejects_wrong_digest_version_and_parser_failure() {
        let (f, digest) = Fixture::new(&format!("{VERSION}\nexit 23"));
        assert_eq!(
            validate_with_digest(
                &f.binary(),
                profile(),
                Duration::from_secs(3),
                &AtomicBool::new(false),
                &"0".repeat(64)
            ),
            Err(ValidationError::Engine(RegistrationError::UnverifiedBinary))
        );
        assert_eq!(
            validate_with_digest(
                &f.binary(),
                profile(),
                Duration::from_secs(3),
                &AtomicBool::new(false),
                &digest
            ),
            Err(ValidationError::ConfigurationRejected(Some(23)))
        );
        let (f, digest) = Fixture::new("if [ \"$1\" = version ]; then echo 'Xray 0.0.0'; fi");
        assert_eq!(
            validate_with_digest(
                &f.binary(),
                profile(),
                Duration::from_secs(3),
                &AtomicBool::new(false),
                &digest
            ),
            Err(ValidationError::VersionMismatch)
        );
    }

    #[test]
    fn timeout_and_cancellation_stop_direct_child() {
        let (f, digest) = Fixture::new(&format!("{VERSION}\nexec /usr/bin/sleep 30"));
        assert_eq!(
            validate_with_digest(
                &f.binary(),
                profile(),
                Duration::from_millis(200),
                &AtomicBool::new(false),
                &digest
            ),
            Err(ValidationError::Engine(RegistrationError::TimedOut))
        );
        let cancel = Arc::new(AtomicBool::new(false));
        let c = cancel.clone();
        let worker = thread::spawn(move || {
            thread::sleep(Duration::from_millis(100));
            c.store(true, Ordering::Release);
        });
        assert_eq!(
            validate_with_digest(
                &f.binary(),
                profile(),
                Duration::from_secs(3),
                &cancel,
                &digest
            ),
            Err(ValidationError::Engine(RegistrationError::Cancelled))
        );
        worker.join().unwrap();
    }
}
