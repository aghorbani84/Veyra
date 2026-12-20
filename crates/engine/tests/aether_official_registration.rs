//! Explicit real-service registration. Never enabled by ordinary test runs.
#![cfg(target_os = "linux")]

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::Duration;
use veyra_engine::aether::register_identity;

#[test]
#[ignore = "contacts the WARP registration service and creates a private identity"]
fn official_aether_registers_masque_identity() {
    assert_eq!(
        std::env::var("VEYRA_ALLOW_REAL_AETHER_REGISTRATION").as_deref(),
        Ok("yes"),
        "explicit registration consent is required"
    );
    let binary = PathBuf::from(std::env::var_os("VEYRA_AETHER_BIN").expect("set VEYRA_AETHER_BIN"));
    let destination = PathBuf::from(
        std::env::var_os("VEYRA_AETHER_IDENTITY_DIR").expect("set VEYRA_AETHER_IDENTITY_DIR"),
    );
    // This operation creates an account and stores credentials. The destination
    // must not exist. No identity contents or paths are printed by this test.
    register_identity(
        &binary,
        &destination,
        Duration::from_secs(120),
        &AtomicBool::new(false),
    )
    .expect("Aether registration did not complete");
    assert!(destination.join("identity.toml").is_file());
}

#[test]
#[ignore = "requires official Aether and an isolated loopback-only network namespace"]
fn official_aether_fails_closed_without_registration_network() {
    use std::fs;
    use veyra_engine::aether::RegistrationError;

    assert_eq!(std::env::var("VEYRA_ISOLATED_NETNS").as_deref(), Ok("1"));
    let devices = fs::read_to_string("/proc/net/dev").expect("network devices unavailable");
    let devices: Vec<_> = devices
        .lines()
        .filter_map(|line| line.split_once(':').map(|(name, _)| name.trim()))
        .collect();
    assert_eq!(devices, ["lo"], "namespace must contain only loopback");
    let routes = fs::read_to_string("/proc/net/route").expect("IPv4 routes unavailable");
    assert!(routes
        .lines()
        .skip(1)
        .all(|line| line.split_whitespace().next() == Some("lo")));
    let routes = fs::read_to_string("/proc/net/ipv6_route").expect("IPv6 routes unavailable");
    assert!(routes
        .lines()
        .all(|line| line.split_whitespace().last() == Some("lo")));
    let binary = PathBuf::from(std::env::var_os("VEYRA_AETHER_BIN").expect("set VEYRA_AETHER_BIN"));
    let parent =
        PathBuf::from(std::env::var_os("VEYRA_TEST_PARENT").expect("set VEYRA_TEST_PARENT"));
    let destination = parent.join(format!("isolated-aether-{}", std::process::id()));
    let result = register_identity(
        &binary,
        &destination,
        Duration::from_secs(15),
        &AtomicBool::new(false),
    );
    // Other errors would not establish that the verified binary reached its
    // registration attempt; timeout alone is ambiguous about which phase ran.
    assert!(
        matches!(result, Err(RegistrationError::EngineExited(_))),
        "expected registration process failure, got {result:?}"
    );
    assert!(!destination.join("identity.toml").exists());
    fs::remove_dir_all(destination).expect("remove disposable test directory");
}
