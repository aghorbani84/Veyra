# Veyra

**One controlled path to the internet.**

Veyra is an early-stage Rust project for a Linux and Windows network chaining
client. The intended desktop framework is Dioxus. [فارسی](README.fa.md)

> **Not a VPN or proxy yet.** The current executable is a development status
> program. It does not run a networking core, route traffic, implement a kill
> switch, or protect traffic. Do not rely on it for privacy or security.

## What exists

- A dependency-free Cargo workspace with a serialized connection-state model.
- Attempt and candidate tokens to reject stale or mismatched modeled evidence.
- Pure decision primitives for outage classification, received-traffic learning,
  and bounded recovery plans, with unit tests.
- A loopback SOCKS5 byte-exchange primitive with fake-peer integration tests;
  it does **not** authenticate an origin or prove a working chain.
- Checked-first batch bookkeeping (no worker scheduler or spare exits yet).
- An experimental fixed-shape Xray JSON renderer and direct-child primitive,
  neither validated against real cores or integrated into the application.
  See the [Linux data-plane evidence and limits](docs/architecture/LINUX_DATA_PLANE.md)
  and [troubleshooting](docs/TROUBLESHOOTING.md).
- A native Linux/Windows CI workflow; the previous foundation passed on both,
  while this revision has not yet been verified in CI.
- Initial [reference investigation](docs/decisions/reference-investigation.md),
  [architecture](docs/architecture/overview.md),
  [threat model](docs/security/threat-model.md),
  [feature/validation matrix](docs/architecture/status.md), and
  [implementation status](IMPLEMENTATION_STATUS.md).

The model does not verify evidence itself and is **not** connected to real
processes, probes, or system networking. It is not a proof of no direct egress.

## Build and test

Install the pinned Rust stable toolchain in `rust-toolchain.toml`, then:

```sh
cargo test --workspace --locked
cargo run --locked -p veyra
```

Linux x86_64 local tests and the release-profile build passed with Rust 1.95.0.
The previous foundation passed native GitHub Actions checks on Linux and
Windows; this revision has not yet run there. Device networking and release
packaging have not been verified. No binaries or release packages are published
by this repository at this stage. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Project status

This is a foundation, not the finished application. Entry and exit cores, network
supervision, Dioxus, persistence, subscriptions, platform integration, actual
privacy guarantees, release automation, and device tests remain to be built.
No release-ready platform is claimed. See the status matrix for details.

Licensed under [AGPL-3.0-only](LICENSE). See [THIRD_PARTY.md](THIRD_PARTY.md).
