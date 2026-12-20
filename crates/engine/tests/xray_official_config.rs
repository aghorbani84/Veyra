//! Opt-in configuration parser test. Never starts a listener or sends traffic.
//! Run only after authenticating the release archive and extracting its binary.
#![cfg(target_os = "linux")]

use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::Ipv4Addr;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use veyra_engine::xray_config::ExperimentalSocksChain;

const MAX_CAPTURE: usize = 8192;
static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

struct Config(PathBuf);
impl Config {
    fn create(contents: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "veyra-xray-{}-{}.json",
            std::process::id(),
            NEXT_FILE.fetch_add(1, Ordering::Relaxed)
        ));
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
            .expect("create restricted test config");
        f.write_all(contents.as_bytes()).expect("write test config");
        Self(path)
    }
}
impl Drop for Config {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn validate(program: &Path, config: &Path) -> (ExitStatus, String) {
    let mut child = Command::new(program)
        .args(["run", "-test", "-c"])
        .arg(config)
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start verified Xray config checker");
    let (tx, rx) = mpsc::channel();
    let streams: [Box<dyn Read + Send>; 2] = [
        Box::new(child.stdout.take().unwrap()),
        Box::new(child.stderr.take().unwrap()),
    ];
    for mut stream in streams {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut captured = Vec::new();
            let mut buffer = [0; 4096];
            loop {
                match stream.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let remaining = MAX_CAPTURE.saturating_sub(captured.len());
                        captured.extend_from_slice(&buffer[..n.min(remaining)]);
                    }
                }
            }
            let _ = tx.send(captured);
        });
    }
    drop(tx);
    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = child.try_wait().expect("check Xray status") {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("Xray config checker timed out");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let mut output = Vec::new();
    for _ in 0..2 {
        if let Ok(part) = rx.recv_timeout(Duration::from_secs(1)) {
            output.extend(part);
        }
    }
    (status, String::from_utf8_lossy(&output).into_owned())
}

#[test]
#[ignore = "requires the exact official checksum-verified Xray release"]
fn official_xray_accepts_renderer_and_rejects_invalid_config() {
    let binary = PathBuf::from(
        std::env::var_os("VEYRA_XRAY_BIN")
            .expect("BLOCKED: set VEYRA_XRAY_BIN to the verified official Xray binary"),
    );
    assert!(
        binary.is_absolute() && binary.is_file(),
        "BLOCKED: Xray binary must be an absolute file path"
    );
    // The digest was measured from the archive after matching the official
    // release checksum. This local check is not race-resistant against an
    // attacker able to replace the executable between hashing and execution.
    let digest = Command::new("/usr/bin/sha256sum")
        .arg(&binary)
        .env_clear()
        .output()
        .expect("BLOCKED: /usr/bin/sha256sum is required");
    assert!(
        digest.status.success(),
        "BLOCKED: failed to hash Xray executable"
    );
    let digest = String::from_utf8(digest.stdout).expect("sha256sum output");
    assert_eq!(
        digest.split_whitespace().next(),
        Some("e87bce586acdb9136aa5b1f1d9c8db9f1ea1d145b6d86368c7f6f662f9f6a66d"),
        "BLOCKED: executable is not the recorded official Xray binary"
    );
    let valid = ExperimentalSocksChain {
        app_port: 19080,
        entry_port: 19081,
        exit_ip: Ipv4Addr::new(8, 8, 8, 8),
        exit_port: 19082,
    }
    .render_unverified()
    .unwrap();
    let valid = Config::create(&valid);
    let invalid = Config::create("{ invalid json");
    let invalid_protocol = Config::create(
        r#"{"inbounds":[{"listen":"127.0.0.1","port":19080,"protocol":"definitely-not-a-protocol"}]}"#,
    );
    let (status, output) = validate(&binary, &valid.0);
    assert!(
        status.success(),
        "generated configuration rejected: {output}"
    );
    let (status, output) = validate(&binary, &invalid.0);
    assert!(
        !status.success(),
        "invalid configuration unexpectedly accepted: {output}"
    );
    let (status, output) = validate(&binary, &invalid_protocol.0);
    assert!(
        !status.success(),
        "invalid protocol unexpectedly accepted: {output}"
    );
}

#[test]
#[ignore = "requires the exact official checksum-verified Xray release"]
fn integrated_validator_accepts_profile_with_official_xray() {
    use std::sync::atomic::AtomicBool;
    use veyra_engine::{profile::Profile, xray_validate::validate_profile};
    let binary = PathBuf::from(std::env::var_os("VEYRA_XRAY_BIN").expect("set VEYRA_XRAY_BIN"));
    let profile = Profile::parse(
        b"version=1\napp_port=19080\nentry_port=19081\nexit_ipv4=8.8.8.8\nexit_port=19082\n",
    )
    .unwrap();
    assert_eq!(
        validate_profile(
            &binary,
            profile,
            Duration::from_secs(20),
            &AtomicBool::new(false)
        ),
        Ok(())
    );
}
