use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};
use veyra_probe::{exchange, ProbeError};

fn local_listener() -> TcpListener {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap()
}

fn read_request(stream: &mut TcpStream) {
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let mut greeting = [0; 3];
    stream.read_exact(&mut greeting).unwrap();
    assert_eq!(greeting, [5, 1, 0]);
    stream.write_all(&[5, 0]).unwrap();
    let mut header = [0; 5];
    stream.read_exact(&mut header).unwrap();
    assert_eq!(&header[..4], &[5, 1, 0, 3]);
    let mut target = vec![0; usize::from(header[4]) + 2];
    stream.read_exact(&mut target).unwrap();
    assert_eq!(&target[..target.len() - 2], b"origin.example");
    assert_eq!(&target[target.len() - 2..], &443_u16.to_be_bytes());
}

fn run_exchange(address: SocketAddr, cancel: &AtomicBool) -> Result<(), ProbeError> {
    exchange(
        address,
        "origin.example",
        443,
        b"request",
        b"response",
        Duration::from_secs(2),
        cancel,
    )
}

#[test]
fn fragmented_socks_response_and_application_data() {
    let listener = local_listener();
    let address = listener.local_addr().unwrap();
    let worker = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        read_request(&mut stream);
        for part in [&[5, 0][..], &[0, 4, 0, 0][..], &[0; 14][..], &[0, 0][..]] {
            stream.write_all(part).unwrap();
        }
        // IPv6 SOCKS reply consists of 4-byte header, 16-byte address and 2-byte port.
        let mut request = [0; 7];
        stream.read_exact(&mut request).unwrap();
        assert_eq!(&request, b"request");
        stream.write_all(b"res").unwrap();
        stream.write_all(b"ponse").unwrap();
    });
    assert_eq!(run_exchange(address, &AtomicBool::new(false)), Ok(()));
    worker.join().unwrap();
}

#[test]
fn domain_reply_is_fully_consumed() {
    let listener = local_listener();
    let address = listener.local_addr().unwrap();
    let worker = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        read_request(&mut stream);
        stream
            .write_all(&[5, 0, 0, 3, 3, b'a', b'b', b'c', 0, 1])
            .unwrap();
        let mut request = [0; 7];
        stream.read_exact(&mut request).unwrap();
        stream.write_all(b"response").unwrap();
    });
    assert_eq!(run_exchange(address, &AtomicBool::new(false)), Ok(()));
    worker.join().unwrap();
}

#[test]
fn socks_rejection_never_sends_application_data() {
    let listener = local_listener();
    let address = listener.local_addr().unwrap();
    let worker = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        read_request(&mut stream);
        stream.write_all(&[5, 5, 0, 1]).unwrap();
        let mut data = [0; 1];
        assert_eq!(stream.read(&mut data).unwrap(), 0);
    });
    assert_eq!(
        run_exchange(address, &AtomicBool::new(false)),
        Err(ProbeError::ProxyRejected(5))
    );
    worker.join().unwrap();
}

#[test]
fn proxy_handshake_alone_cannot_count_as_data_exchange() {
    let listener = local_listener();
    let address = listener.local_addr().unwrap();
    let worker = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        read_request(&mut stream);
        stream.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 1]).unwrap();
        let mut request = [0; 7];
        stream.read_exact(&mut request).unwrap();
        // Close without application data.
    });
    assert_eq!(
        run_exchange(address, &AtomicBool::new(false)),
        Err(ProbeError::Io(std::io::ErrorKind::UnexpectedEof))
    );
    worker.join().unwrap();
}

#[test]
fn proxy_blackhole_obeys_deadline_and_cancellation() {
    let listener = local_listener();
    let address = listener.local_addr().unwrap();
    let (ready_tx, ready_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let peer = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut greeting = [0; 3];
        stream.read_exact(&mut greeting).unwrap();
        ready_tx.send(()).unwrap();
        release_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    });
    let cancelled = Arc::new(AtomicBool::new(false));
    let flag = cancelled.clone();
    let probe = thread::spawn(move || run_exchange(address, &flag));
    ready_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    let start = Instant::now();
    cancelled.store(true, Ordering::Release);
    assert_eq!(probe.join().unwrap(), Err(ProbeError::Cancelled));
    assert!(start.elapsed() < Duration::from_secs(1));
    release_tx.send(()).unwrap();
    peer.join().unwrap();
}

#[test]
fn stalled_peer_cannot_extend_overall_deadline() {
    let listener = local_listener();
    let address = listener.local_addr().unwrap();
    let (release_tx, release_rx) = mpsc::channel();
    let worker = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut greeting = [0; 3];
        stream.read_exact(&mut greeting).unwrap();
        release_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    });
    let start = Instant::now();
    assert_eq!(
        exchange(
            address,
            "origin.example",
            443,
            b"x",
            b"y",
            Duration::from_millis(120),
            &AtomicBool::new(false)
        ),
        Err(ProbeError::Timeout)
    );
    assert!(start.elapsed() < Duration::from_secs(1));
    release_tx.send(()).unwrap();
    worker.join().unwrap();
}

#[test]
fn absent_proxy_does_not_dial_destination_directly() {
    let target = local_listener();
    target.set_nonblocking(true).unwrap();
    let target_port = target.local_addr().unwrap().port();
    let unavailable = local_listener();
    let unavailable_address = unavailable.local_addr().unwrap();
    drop(unavailable);
    let result = exchange(
        unavailable_address,
        "localhost",
        target_port,
        b"x",
        b"y",
        Duration::from_secs(1),
        &AtomicBool::new(false),
    );
    assert_eq!(result, Err(ProbeError::ProxyUnavailable));
    assert_eq!(
        target.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn rejects_unsafe_or_unbounded_parameters() {
    let proxy: SocketAddr = "127.0.0.1:9".parse().unwrap();
    let nonlocal: SocketAddr = "192.0.2.1:9".parse().unwrap();
    let cancel = AtomicBool::new(false);
    for (address, host, port, duration) in [
        (nonlocal, "example.org", 80, Duration::from_secs(1)),
        (proxy, "example.org\r\n", 80, Duration::from_secs(1)),
        (proxy, "example..org", 80, Duration::from_secs(1)),
        (proxy, "example.org", 0, Duration::from_secs(1)),
        (proxy, "example.org", 80, Duration::ZERO),
        (proxy, "example.org", 80, Duration::from_secs(31)),
    ] {
        assert_eq!(
            exchange(address, host, port, b"x", b"y", duration, &cancel),
            Err(ProbeError::InvalidInput)
        );
    }
    assert_eq!(
        exchange(
            proxy,
            "example.org",
            80,
            b"",
            b"y",
            Duration::from_secs(1),
            &cancel
        ),
        Err(ProbeError::InvalidInput)
    );
    assert_eq!(
        exchange(
            proxy,
            "example.org",
            80,
            b"x",
            &[0; 4097],
            Duration::from_secs(1),
            &cancel
        ),
        Err(ProbeError::InvalidInput)
    );
    cancel.store(true, Ordering::Release);
    assert_eq!(
        exchange(
            proxy,
            "example.org",
            80,
            b"x",
            b"y",
            Duration::from_secs(1),
            &cancel
        ),
        Err(ProbeError::Cancelled)
    );
}

#[test]
fn wrong_application_bytes_are_not_success() {
    let listener = local_listener();
    let address = listener.local_addr().unwrap();
    let peer = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        read_request(&mut stream);
        stream.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 1]).unwrap();
        let mut request = [0; 7];
        stream.read_exact(&mut request).unwrap();
        stream.write_all(b"badbytes").unwrap();
    });
    assert_eq!(
        run_exchange(address, &AtomicBool::new(false)),
        Err(ProbeError::UnexpectedResponse)
    );
    peer.join().unwrap();
}

#[test]
fn rejects_unsupported_method_and_malformed_connect_reply() {
    let listener = local_listener();
    let address = listener.local_addr().unwrap();
    let peer = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut greeting = [0; 3];
        stream.read_exact(&mut greeting).unwrap();
        stream.write_all(&[5, 2]).unwrap();
    });
    assert_eq!(
        run_exchange(address, &AtomicBool::new(false)),
        Err(ProbeError::Protocol)
    );
    peer.join().unwrap();

    let listener = local_listener();
    let address = listener.local_addr().unwrap();
    let peer = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        read_request(&mut stream);
        stream.write_all(&[5, 0, 0, 99]).unwrap();
    });
    assert_eq!(
        run_exchange(address, &AtomicBool::new(false)),
        Err(ProbeError::Protocol)
    );
    peer.join().unwrap();
}
