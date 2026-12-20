//! Bounded byte exchange through an explicitly supplied loopback SOCKS5 proxy.
//!
//! This is a transport primitive, **not** proof of an Aether/Xray chain,
//! authenticated origin, country, DNS or operating-system routing. Callers
//! must not use a successful exchange by itself as a connected-state gate.
//! It performs no DNS resolution and never attempts a direct target connection.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const MAX_DURATION: Duration = Duration::from_secs(30);
const IO_SLICE: Duration = Duration::from_millis(50);
const MAX_DATA: usize = 4096;

/// Errors intentionally do not contain destination, request, response or secrets.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProbeError {
    InvalidInput,
    Cancelled,
    Timeout,
    ProxyUnavailable,
    Protocol,
    ProxyRejected(u8),
    UnexpectedResponse,
    Io(io::ErrorKind),
}

impl std::fmt::Display for ProbeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidInput => write!(f, "invalid probe parameters"),
            Self::Cancelled => write!(f, "probe cancelled"),
            Self::Timeout => write!(f, "probe timed out"),
            Self::ProxyUnavailable => write!(f, "loopback proxy unavailable"),
            Self::Protocol => write!(f, "invalid SOCKS5 reply"),
            Self::ProxyRejected(code) => write!(f, "SOCKS5 connect rejected ({code})"),
            Self::UnexpectedResponse => write!(f, "probe response did not match"),
            Self::Io(kind) => write!(f, "probe I/O error: {kind:?}"),
        }
    }
}

impl std::error::Error for ProbeError {}

/// Request an exchange only through `proxy`. `destination` is an ASCII DNS name
/// sent to the proxy (never resolved locally). Both payload and expected prefix
/// must be nonempty and at most 4096 bytes. Timeout is capped at 30 seconds.
///
/// A matching plaintext response is not origin-authenticated; a malicious proxy
/// can fabricate it. Future chain health checks need authenticated application
/// traffic plus independent routing and process-liveness evidence. The caller
/// should run this blocking operation off its UI thread. Cancellation is checked
/// before connection and between I/O operations; the initial loopback connection
/// can take up to 50 ms before cancellation is observed.
pub fn exchange(
    proxy: SocketAddr,
    destination: &str,
    port: u16,
    request: &[u8],
    expected_prefix: &[u8],
    timeout: Duration,
    cancelled: &AtomicBool,
) -> Result<(), ProbeError> {
    if !proxy.ip().is_loopback()
        || proxy.port() == 0
        || port == 0
        || !valid_dns_name(destination)
        || request.is_empty()
        || request.len() > MAX_DATA
        || expected_prefix.is_empty()
        || expected_prefix.len() > MAX_DATA
        || timeout.is_zero()
        || timeout > MAX_DURATION
    {
        return Err(ProbeError::InvalidInput);
    }

    let deadline = Instant::now() + timeout;
    let mut operation = Operation {
        deadline,
        cancelled,
    };
    operation.check()?;
    // No target dial or fallback exists: only the supplied loopback address is dialed.
    let connect_budget = operation.remaining()?.min(IO_SLICE);
    if connect_budget.is_zero() {
        return Err(ProbeError::Timeout);
    }
    let mut stream = match TcpStream::connect_timeout(&proxy, connect_budget) {
        Ok(stream) => stream,
        Err(_) => {
            operation.check()?;
            return Err(ProbeError::ProxyUnavailable);
        }
    };
    stream.set_read_timeout(Some(IO_SLICE)).map_err(io_error)?;
    stream.set_write_timeout(Some(IO_SLICE)).map_err(io_error)?;
    operation.check()?;

    operation.write_all(&mut stream, &[5, 1, 0])?;
    let mut method = [0; 2];
    operation.read_exact(&mut stream, &mut method)?;
    if method != [5, 0] {
        return Err(ProbeError::Protocol);
    }

    let mut connect = Vec::with_capacity(destination.len() + 7);
    connect.extend_from_slice(&[5, 1, 0, 3, destination.len() as u8]);
    connect.extend_from_slice(destination.as_bytes());
    connect.extend_from_slice(&port.to_be_bytes());
    operation.write_all(&mut stream, &connect)?;

    let mut header = [0; 4];
    operation.read_exact(&mut stream, &mut header)?;
    if header[0] != 5 || header[2] != 0 {
        return Err(ProbeError::Protocol);
    }
    if header[1] != 0 {
        return Err(ProbeError::ProxyRejected(header[1]));
    }
    let address_len = match header[3] {
        1 => 4,
        4 => 16,
        3 => {
            let mut len = [0];
            operation.read_exact(&mut stream, &mut len)?;
            if len[0] == 0 {
                return Err(ProbeError::Protocol);
            }
            usize::from(len[0])
        }
        _ => return Err(ProbeError::Protocol),
    };
    let mut bound_address = [0; 257];
    operation.read_exact(&mut stream, &mut bound_address[..address_len + 2])?;

    operation.write_all(&mut stream, request)?;
    let mut response = vec![0; expected_prefix.len()];
    operation.read_exact(&mut stream, &mut response)?;
    if response != expected_prefix {
        return Err(ProbeError::UnexpectedResponse);
    }
    operation.check()
}

fn valid_dns_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 253
        && name.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

fn io_error(error: io::Error) -> ProbeError {
    ProbeError::Io(error.kind())
}

struct Operation<'a> {
    deadline: Instant,
    cancelled: &'a AtomicBool,
}

impl Operation<'_> {
    fn check(&self) -> Result<(), ProbeError> {
        if self.cancelled.load(Ordering::Acquire) {
            return Err(ProbeError::Cancelled);
        }
        if Instant::now() >= self.deadline {
            return Err(ProbeError::Timeout);
        }
        Ok(())
    }

    fn remaining(&self) -> Result<Duration, ProbeError> {
        self.check()?;
        Ok(self.deadline.saturating_duration_since(Instant::now()))
    }

    fn read_exact(&mut self, stream: &mut TcpStream, mut buf: &mut [u8]) -> Result<(), ProbeError> {
        while !buf.is_empty() {
            let timeout = self.remaining()?.min(IO_SLICE);
            if timeout.is_zero() {
                return Err(ProbeError::Timeout);
            }
            stream.set_read_timeout(Some(timeout)).map_err(io_error)?;
            match stream.read(buf) {
                Ok(0) => return Err(ProbeError::Io(io::ErrorKind::UnexpectedEof)),
                Ok(n) => buf = &mut buf[n..],
                Err(e) if retryable(e.kind()) => continue,
                Err(e) => return Err(io_error(e)),
            }
        }
        self.check()
    }

    fn write_all(&mut self, stream: &mut TcpStream, mut buf: &[u8]) -> Result<(), ProbeError> {
        while !buf.is_empty() {
            let timeout = self.remaining()?.min(IO_SLICE);
            if timeout.is_zero() {
                return Err(ProbeError::Timeout);
            }
            stream.set_write_timeout(Some(timeout)).map_err(io_error)?;
            match stream.write(buf) {
                Ok(0) => return Err(ProbeError::Io(io::ErrorKind::WriteZero)),
                Ok(n) => buf = &buf[n..],
                Err(e) if retryable(e.kind()) => continue,
                Err(e) => return Err(io_error(e)),
            }
        }
        self.check()
    }
}

fn retryable(kind: io::ErrorKind) -> bool {
    matches!(
        kind,
        io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
    )
}
