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
