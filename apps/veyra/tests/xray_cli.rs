#![cfg(target_os = "linux")]
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);
const PROFILE: &str =
    "version=1\napp_port=19080\nentry_port=19081\nexit_ipv4=8.8.8.8\nexit_port=19082\n";
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "veyra-xray-cli-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn rejects_unverified_binary_without_revealing_profile() {
    let tmp = Temp::new();
    let profile = tmp.0.join("profile-secret-marker");
    let binary = tmp.0.join("binary");
    fs::write(&profile, PROFILE).unwrap();
    fs::write(&binary, b"not the official executable").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_veyra"))
        .args(["--check-xray-profile"])
        .arg(profile)
        .arg(binary)
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("UnverifiedBinary"));
    assert!(!String::from_utf8_lossy(&out.stderr).contains("8.8.8.8"));
    assert!(!String::from_utf8_lossy(&out.stderr).contains("profile-secret-marker"));
}

#[test]
#[ignore = "requires the exact official checksum-verified Xray release"]
fn official_xray_validates_profile_through_cli() {
    let tmp = Temp::new();
    let profile = tmp.0.join("profile");
    fs::write(&profile, PROFILE).unwrap();
    let binary = std::env::var_os("VEYRA_XRAY_BIN").expect("set VEYRA_XRAY_BIN");
    let out = Command::new(env!("CARGO_BIN_EXE_veyra"))
        .arg("--check-xray-profile")
        .arg(profile)
        .arg(binary)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "official validation failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("No tunnel"));
    assert!(!text.contains("8.8.8.8"));
}
