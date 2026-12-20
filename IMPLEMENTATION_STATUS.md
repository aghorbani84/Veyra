# Implementation status

Updated 2026-12-20. This is not a release or security certification.

| Milestone | State | Evidence and remaining work |
|---|---|---|
| M0 audit | partial | Foundation commit verified as ancestor; all workspace Rust and current CI/docs read. Targeted source inspection recorded in `docs/research/REFERENCE_IMPLEMENTATIONS.md`; remaining full audits and exact release verification are open. |
| M1 domain/model | partial | Existing 11 tests independently reproduced on Linux. Controller is a state model, not an evidence verifier; persistence, actual async owner and additional failure paths are missing. |
| M2 cores | not implemented | No pinned or downloaded core; no safe Xray config generation, process supervision, credentials or real chain proof. |
| M3 selection | partial | Added checked-first serial batch bookkeeping with tests; caller assertions are not evidence and there are no worker tasks, actual cancellation, spare scheduler or real candidate probes. |
| M4/M5 platforms | not implemented | No TUN, OS routes, DNS, kill switch, helper or device validation. |
| M6 UI | not implemented | No Dioxus dependency or GUI. Registry and native toolchain availability must be addressed. |
| M7 persistence/features | not implemented | No secret store, subscriptions, localization UI, speed test or IP quality. |
| M8 security/testing | partial | Added bounded loopback SOCKS5 application-byte exchange and 10 fake-peer integration tests. It has no TLS or authenticated origin and **cannot establish a verified chain**. No device leak testing. |
| M9/M10 release | not implemented | No packaging, core verification, release automation, SBOM, signing, or native installer validation. No release artifacts. |

Validation of this revision in this sandbox: `cargo test --workspace --locked`
(16 unit tests and 10 fake-peer integration tests) and
`cargo build --workspace --release --locked` on Linux x86_64, Rust 1.95.0.
The previous foundation's GitHub Actions run succeeded on Linux and Windows;
this revision has not run in CI or on Windows. Rustfmt 1.88 and Clippy 1.88
(`--ignore-rust-version`) passed locally as additional checks; the pinned 1.95
rustfmt and Clippy are not installed in this sandbox. Access to
`index.crates.io` and `static.rust-lang.org` is blocked and `cargo-deny` is not
installed. Downloading the official Aether v2.5.0 Linux asset via `gh release
download` failed because its GitHub release-assets host is not reachable; the
core was not downloaded or integrated. `pkg-config` and native desktop WebView
prerequisites are not available in this environment. Rust 1.95 compiler components were independently hash-checked
against published package manifests before use; they were not added to Git.

**Do not use the executable for privacy or security.** It does not connect or
protect traffic. No claim of a functional chain, direct-egress prevention on an
actual deployment, or leak protection is made.
