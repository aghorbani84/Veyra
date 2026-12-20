# Feature and evidence matrix

Legend: **yes** = demonstrated at the named scope; **no** = absent or not
observed. Unit tests cover only pure models and cannot prove device behavior.

| Feature | Implemented | Unit-tested | Integration-tested | CI-verified | Device-verified | Release-ready |
|---|---|---|---|---|---|---|
| Connection-state model | partial | yes, Linux | no | no | no | no |
| Outage, ghost and learning decisions | partial | yes, Linux | no | no | no | no |
| Bounded unique recovery plan | yes, pure function | yes, Linux | no | no | no | no |
| Core supervision and verified chain | no | no | no | no | no | no |
| Exit parsing, checked-first and spares | no | no | no | no | no | no |
| Subscriptions and persistent secrets | no | no | no | no | no | no |
| Linux TUN, routes, DNS, nftables and helper | no | no | no | no | no | no |
| Windows Wintun, WFP, proxy and helper | no | no | no | no | no | no |
| Dioxus desktop, accessibility, i18n | no | no | no | no | no | no |
| Packaging, release workflow, SBOM and signing | no | no | no | no | no | no |

## Acceptance criteria before first release

- Prove each core's exact config, distribution rights, hashes, and process
  lifecycle. Real probes must be bound to the intended entry and exit; exercise
  direct-fallback attempts and packet-level leakage under faults.
- Test IPv4, IPv6, DNS, core crashes, cancellation, route transitions, firewall
  persistence, and conflict-aware state restoration on each supported OS.
- Verify normal-user UI, helper authentication/authorization, OS-backed secrets,
  bounded logs/downloads, and complete English/Persian accessibility.
- Native CI and real devices must pass; packaging, uninstall, checksums, SBOM,
  attestations, signing policy and release assets must be independently checked.

Local Linux validation: `cargo test --workspace --locked` (11 unit tests) and
`cargo build --release --workspace --locked`, Rust 1.95.0. No Windows runner,
physical network, release artifact, CI execution, benchmark or leak test has
been validated. The 1.95.0 rustfmt and Clippy tools were not available locally.
