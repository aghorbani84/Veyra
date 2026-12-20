# Veyra

**One controlled path to the internet.**

Veyra is an early-stage Rust project for a Linux and Windows network chaining
client. The intended desktop framework is Dioxus. [فارسی](README.fa.md)

> **Not a VPN or proxy yet.** The current executable is a development status
> program. An explicit experimental registration command can contact WARP,
> but it does not start a tunnel, route traffic, implement a kill switch, or
> protect traffic. Do not rely on it for privacy or security.

## What exists

- A dependency-free Cargo workspace with a serialized connection-state model.
- Attempt and candidate tokens to reject stale or mismatched modeled evidence.
- Pure decision primitives for outage classification, received-traffic learning,
  and bounded recovery plans, with unit tests.
- A loopback SOCKS5 byte-exchange primitive with fake-peer integration tests;
  it does **not** authenticate an origin or prove a working chain.
- Checked-first batch bookkeeping (no worker scheduler or spare exits yet).
- A bounded, versioned, non-secret experimental profile syntax checker and
  background monitoring of two direct test children; neither starts real cores.
- An experimental fixed-shape Xray JSON renderer and caller-polled two-child
  supervisor. A single renderer sample passed the real Xray config checker;
  no core supervision or data plane is integrated into the application. On
  Linux x86_64, `--check-xray-profile` stages the exact v26.11.9 binary and
  invokes its parser on the generated configuration; this does not start a
  proxy or prove the chain.
  See the [Linux data-plane evidence and limits](docs/architecture/LINUX_DATA_PLANE.md)
  and [troubleshooting](docs/TROUBLESHOOTING.md).
- An experimental Linux x86_64 Aether identity registration command, tested
  with fake processes but **not yet verified with the real registration service**.
  It neither starts a tunnel nor establishes a protected path. See
  [registration safety and opt-in testing](docs/testing/README.md#aether-registration).
- A native Linux/Windows CI workflow, passing for the tested branch revision.
- Initial [reference investigation](docs/decisions/reference-investigation.md),
  [architecture](docs/architecture/overview.md),
  [threat model](docs/security/THREAT_MODEL.md),
  [feature/validation matrix](docs/architecture/status.md), and
  [implementation status](IMPLEMENTATION_STATUS.md).

The model does not verify evidence itself and is **not** connected to a real
engine tunnel, chain-bound probes, or system networking. It is not a proof of no direct egress.

## Build and test

Install the pinned Rust stable toolchain in `rust-toolchain.toml`, then:

```sh
cargo test --workspace --locked
cargo run --locked -p veyra
cargo run --locked -p veyra -- --check-profile /path/to/profile
# Linux x86_64; requires the exact official Xray v26.11.9 executable:
cargo run --locked -p veyra -- --check-xray-profile /path/to/profile /absolute/path/to/xray
```

The optional profile checker accepts only this non-secret prototype format:

```text
version=1
app_port=19080
entry_port=19081
exit_ipv4=8.8.8.8
exit_port=19082
```

The address is a syntax example, not a working exit. Unknown fields, including
credential fields, are rejected. This is not an Xray JSON import, credential
storage, endpoint verification or connection command. It reads only regular
files with a size cap; Linux rejects final-component symlinks without following
and avoids blocking on FIFOs. Ancestor and same-user races remain. No engine is launched, and no connectivity is verified.

Linux x86_64 local tests and the release-profile build passed with Rust 1.95.0.
Branch revision `e9ef38e` passed native GitHub Actions checks on Linux and
Windows. Device networking and release packaging have not been verified. No binaries or release packages are published
by this repository at this stage. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Project status

This is a foundation, not the finished application. Entry and exit cores, network
supervision, Dioxus, persistence, subscriptions, platform integration, actual
privacy guarantees, release automation, and device tests remain to be built.
No release-ready platform is claimed. See the status matrix for details.

Licensed under [AGPL-3.0-only](LICENSE). See [THIRD_PARTY.md](THIRD_PARTY.md).
