//! Real Aether startup observation in a loopback-only network namespace.
//! This verifies neither registration nor WARP connectivity.
#![cfg(target_os = "linux")]

use std::fs;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

struct Cleanup {
    child: Child,
    dir: PathBuf,
}
impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
#[ignore = "requires official Aether and a loopback-only network namespace"]
fn listener_is_not_proof_of_tunnel_readiness() {
    assert_eq!(std::env::var("VEYRA_ISOLATED_NETNS").as_deref(), Ok("1"));
    let dev = fs::read_to_string("/proc/net/dev").unwrap();
    let names: Vec<_> = dev
        .lines()
        .filter_map(|line| line.split_once(':').map(|(name, _)| name.trim()))
        .collect();
    assert_eq!(names, ["lo"]);
    let routes = fs::read_to_string("/proc/net/route").unwrap();
    assert!(routes
        .lines()
        .skip(1)
        .all(|line| line.split_whitespace().next() == Some("lo")));
    let routes = fs::read_to_string("/proc/net/ipv6_route").unwrap();
    assert!(routes
        .lines()
        .all(|line| line.split_whitespace().last() == Some("lo")));

    let binary = PathBuf::from(std::env::var_os("VEYRA_AETHER_BIN").expect("set VEYRA_AETHER_BIN"));
    assert!(binary.is_absolute() && binary.is_file());
    let digest = Command::new("/usr/bin/sha256sum")
        .arg(&binary)
        .env_clear()
        .output()
        .unwrap();
    assert!(digest.status.success());
    assert_eq!(
        String::from_utf8(digest.stdout)
            .unwrap()
            .split_whitespace()
            .next(),
        Some("8b366350973bcc69608cd3fa784cf49e720b11b256b39a7a7e48734afadda968")
    );

    // Hold the registration API connection open without issuing any response.
    // No identity or fake successful registration is supplied.
    let api = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let api_addr = api.local_addr().unwrap();
    let reservation = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let socks_addr: SocketAddr = reservation.local_addr().unwrap();
    let parent =
        PathBuf::from(std::env::var_os("VEYRA_TEST_PARENT").expect("set VEYRA_TEST_PARENT"));
    let dir = parent.join(format!("aether-startup-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    drop(reservation);
    let child = Command::new(binary)
        .args([
            "--masque",
            "--turbo",
            "--bind",
            &socks_addr.to_string(),
            "--api-address",
            &api_addr.to_string(),
            "--masque-config",
        ])
        .arg(dir.join("identity.toml"))
        .arg("--config")
        .arg(dir.join("base.toml"))
        .current_dir(&dir)
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut cleanup = Cleanup { child, dir };
    let deadline = Instant::now() + Duration::from_secs(8);
    let mut socket = loop {
        match TcpStream::connect_timeout(&socks_addr, Duration::from_millis(100)) {
            Ok(socket) => break socket,
            Err(_) => {
                assert!(
                    cleanup.child.try_wait().unwrap().is_none(),
                    "Aether exited before binding"
                );
                assert!(Instant::now() < deadline, "Aether did not bind in time");
                thread::sleep(Duration::from_millis(10));
            }
        }
    };
    socket
        .set_read_timeout(Some(Duration::from_millis(300)))
        .unwrap();
    socket.write_all(&[5, 1, 0]).unwrap();
    let mut reply = [0_u8; 2];
    assert!(
        socket.read_exact(&mut reply).is_err(),
        "SOCKS handshake unexpectedly completed before identity or tunnel"
    );
    assert!(!cleanup.dir.join("identity.toml").exists());
    assert!(cleanup.child.try_wait().unwrap().is_none());
    drop(api);
}
