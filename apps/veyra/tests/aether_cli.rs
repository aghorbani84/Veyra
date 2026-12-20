#![cfg(target_os = "linux")]

use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);

#[test]
fn unverified_candidate_is_not_run_or_echoed_by_cli() {
    let root = std::env::temp_dir().join(format!(
        "veyra-aether-cli-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&root).unwrap();
    let binary = root.join("secret-marker-candidate");
    fs::write(&binary, b"not an official binary").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_veyra"))
        .arg("--register-aether")
        .arg(&binary)
        .arg(root.join("identity"))
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("UnverifiedBinary"));
    assert!(!String::from_utf8_lossy(&output.stderr).contains("secret-marker"));
    assert!(!String::from_utf8_lossy(&output.stdout).contains("secret-marker"));
    assert!(!root.join("identity/.aether-verified-executable").exists());
    fs::remove_dir_all(root).unwrap();
}
