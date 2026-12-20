use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);
const VALID: &str =
    "version=1\napp_port=19080\nentry_port=19081\nexit_ipv4=8.8.8.8\nexit_port=19082\n";

struct TempDir(PathBuf);
impl TempDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "veyra-profile-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn valid_profile_only_reports_syntax_and_no_protection() {
    let tmp = TempDir::new();
    let profile = tmp.0.join("profile");
    fs::write(&profile, VALID).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_veyra"))
        .arg("--check-profile")
        .arg(profile)
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("No engine was started"));
    assert!(stdout.contains("protection are not verified"));
}

#[test]
fn invalid_profile_is_rejected_without_echoing_secrets() {
    let tmp = TempDir::new();
    let profile = tmp.0.join("profile");
    fs::write(&profile, format!("{VALID}password=very-sensitive-marker\n")).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_veyra"))
        .arg("--check-profile")
        .arg(profile)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(!String::from_utf8_lossy(&output.stdout).contains("very-sensitive-marker"));
    assert!(!String::from_utf8_lossy(&output.stderr).contains("very-sensitive-marker"));
}

#[test]
fn oversized_and_non_file_inputs_fail() {
    let tmp = TempDir::new();
    let profile = tmp.0.join("profile");
    fs::write(&profile, vec![b'x'; 4097]).unwrap();
    for path in [&profile, &tmp.0, &tmp.0.join("missing")] {
        let output = Command::new(env!("CARGO_BIN_EXE_veyra"))
            .arg("--check-profile")
            .arg(path)
            .output()
            .unwrap();
        assert!(!output.status.success());
    }
}

#[test]
#[cfg(unix)]
fn symlink_profile_is_rejected() {
    use std::os::unix::fs::symlink;
    let tmp = TempDir::new();
    let profile = tmp.0.join("profile");
    let link = tmp.0.join("link");
    fs::write(&profile, VALID).unwrap();
    symlink(&profile, &link).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_veyra"))
        .arg("--check-profile")
        .arg(link)
        .output()
        .unwrap();
    assert!(!output.status.success());
}

#[test]
#[cfg(target_os = "linux")]
fn fifo_profile_is_rejected_without_blocking() {
    use std::process::Stdio;
    use std::time::{Duration, Instant};
    let tmp = TempDir::new();
    let fifo = tmp.0.join("fifo");
    assert!(Command::new("/usr/bin/mkfifo")
        .arg(&fifo)
        .status()
        .unwrap()
        .success());
    let mut child = Command::new(env!("CARGO_BIN_EXE_veyra"))
        .arg("--check-profile")
        .arg(fifo)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(!status.success());
            break;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("FIFO profile read blocked");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
