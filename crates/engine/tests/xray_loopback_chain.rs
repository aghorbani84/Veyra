//! Official Xray + fake SOCKS entry/exit in a loopback-only Linux namespace.
//! This is not an Aether, real exit, egress, DNS-leak, or production safety test.
#![cfg(target_os = "linux")]

use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::{Duration, Instant};
use veyra_engine::xray_config::ExperimentalSocksChain;

const TIMEOUT: Duration = Duration::from_secs(5);
const EXIT_PORT: u16 = 19082;

struct ConfigFile(PathBuf);
impl Drop for ConfigFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

struct ChildGuard(Child);
impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn check_isolation() {
    assert_eq!(
        std::env::var("VEYRA_ISOLATED_NETNS").as_deref(),
        Ok("1"),
        "BLOCKED: requires an isolated, loopback-only network namespace"
    );
    let dev = fs::read_to_string("/proc/net/dev").expect("BLOCKED: /proc/net/dev required");
    let devices: Vec<_> = dev
        .lines()
        .filter_map(|line| line.split_once(':').map(|(name, _)| name.trim()))
        .collect();
    assert_eq!(
        devices,
        ["lo"],
        "BLOCKED: namespace must contain only loopback"
    );
    let routes = fs::read_to_string("/proc/net/route").expect("BLOCKED: route table required");
    assert!(
        routes
            .lines()
            .skip(1)
            .all(|line| line.split_whitespace().next() == Some("lo")),
        "BLOCKED: non-loopback IPv4 route"
    );
    let routes6 =
        fs::read_to_string("/proc/net/ipv6_route").expect("BLOCKED: IPv6 route table required");
    assert!(
        routes6
            .lines()
            .all(|line| line.split_whitespace().last() == Some("lo")),
        "BLOCKED: non-loopback IPv6 route"
    );
}

fn verified_binary() -> PathBuf {
    let path = PathBuf::from(
        std::env::var_os("VEYRA_XRAY_BIN").expect("BLOCKED: VEYRA_XRAY_BIN required"),
    );
    assert!(path.is_absolute() && path.is_file());
    let digest = Command::new("/usr/bin/sha256sum")
        .arg(&path)
        .env_clear()
        .output()
        .expect("BLOCKED: sha256sum required");
    assert!(digest.status.success());
    assert_eq!(
        String::from_utf8(digest.stdout)
            .unwrap()
            .split_whitespace()
            .next(),
        Some("e87bce586acdb9136aa5b1f1d9c8db9f1ea1d145b6d86368c7f6f662f9f6a66d"),
        "BLOCKED: wrong Xray binary"
    );
    path
}

fn handshake(stream: &mut TcpStream) -> (Vec<u8>, u16) {
    let mut greeting = [0; 2];
    stream.read_exact(&mut greeting).unwrap();
    assert_eq!(greeting[0], 5);
    assert!(greeting[1] > 0);
    let mut methods = vec![0; usize::from(greeting[1])];
    stream.read_exact(&mut methods).unwrap();
    assert!(methods.contains(&0));
    stream.write_all(&[5, 0]).unwrap();
    let mut header = [0; 4];
    stream.read_exact(&mut header).unwrap();
    assert_eq!(&header[..3], &[5, 1, 0]);
    let len = match header[3] {
        1 => 4,
        3 => {
            let mut len = [0];
            stream.read_exact(&mut len).unwrap();
            usize::from(len[0])
        }
        4 => 16,
        other => panic!("unexpected SOCKS address type {other}"),
    };
    let mut address = vec![0; len];
    stream.read_exact(&mut address).unwrap();
    let mut port = [0; 2];
    stream.read_exact(&mut port).unwrap();
    stream.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 1]).unwrap();
    (address, u16::from_be_bytes(port))
}

fn fake_entry(listener: TcpListener) {
    listener.set_nonblocking(true).unwrap();
    let deadline = Instant::now() + TIMEOUT;
    let mut stream = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < deadline =>
            {
                thread::sleep(Duration::from_millis(10))
            }
            Err(error) => panic!("mock entry accept: {error}"),
        }
    };
    stream.set_read_timeout(Some(TIMEOUT)).unwrap();
    stream.set_write_timeout(Some(TIMEOUT)).unwrap();
    // Outer SOCKS request targets the configured numeric exit, but the fake
    // entry never dials it. The subsequent bytes are the fake exit protocol.
    assert_eq!(handshake(&mut stream), (vec![8, 8, 8, 8], EXIT_PORT));
    assert_eq!(
        handshake(&mut stream),
        (b"controlled.invalid".to_vec(), 443)
    );
    let mut request = [0; 7];
    stream.read_exact(&mut request).unwrap();
    assert_eq!(&request, b"request");
    stream.write_all(b"response").unwrap();
}

#[test]
#[ignore = "requires verified Xray in a loopback-only Linux network namespace"]
fn official_xray_uses_entry_for_nested_socks_exchange() {
    check_isolation();
    let binary = verified_binary();
    let entry = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let entry_port = entry.local_addr().unwrap().port();
    let reserved = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let app_port = reserved.local_addr().unwrap().port();
    let config = ExperimentalSocksChain {
        app_port,
        entry_port,
        exit_ip: Ipv4Addr::new(8, 8, 8, 8),
        exit_port: EXIT_PORT,
    }
    .render_unverified()
    .unwrap();
    let path =
        std::env::temp_dir().join(format!("veyra-xray-loopback-{}.json", std::process::id()));
    let config_file = ConfigFile(path);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&config_file.0)
        .unwrap();
    file.write_all(config.as_bytes()).unwrap();
    drop(file);
    drop(reserved);
    let child = Command::new(binary)
        .args(["run", "-c"])
        .arg(&config_file.0)
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut cleanup = ChildGuard(child);
    let addr = (Ipv4Addr::LOCALHOST, app_port).into();
    let deadline = Instant::now() + TIMEOUT;
    loop {
        if TcpStream::connect_timeout(&addr, Duration::from_millis(50)).is_ok() {
            break;
        }
        assert!(
            cleanup.0.try_wait().unwrap().is_none(),
            "Xray exited before inbound was ready"
        );
        assert!(Instant::now() < deadline, "Xray inbound readiness timeout");
        thread::sleep(Duration::from_millis(10));
    }
    let fake = thread::spawn(move || fake_entry(entry));
    let result = veyra_probe::exchange(
        addr,
        "controlled.invalid",
        443,
        b"request",
        b"response",
        TIMEOUT,
        &AtomicBool::new(false),
    );
    fake.join().expect("fake entry/exit failed");
    assert_eq!(result, Ok(()));
    // The fake entry and its listener are now gone. The isolated namespace has
    // no route to the nominal exit; the request must not succeed.
    assert!(veyra_probe::exchange(
        addr,
        "controlled.invalid",
        443,
        b"request",
        b"response",
        Duration::from_secs(2),
        &AtomicBool::new(false)
    )
    .is_err());
}
