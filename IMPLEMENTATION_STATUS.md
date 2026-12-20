# Implementation status

Updated 2026-12-20. **Veyra is not a working VPN or proxy and provides no
network protection.** The CLI does not start a tunnel, expose an application
proxy, or change OS networking. Explicit Aether registration contacts WARP. No release candidate exists.

| Feature | Status | Verification level and evidence / limitation |
|---|---|---|
| Official engine artifacts | PARTIALLY IMPLEMENTED | **REAL-ENGINE VERIFIED:** official Aether v2.5.0 and Xray v26.11.9 Linux x86_64 archives matched published checksums on a temporary runner. No signature verified, complete distribution/license audit or bundled binaries. [Audit](docs/security/THIRD_PARTY_LICENSE_AUDIT.md). |
| Xray configuration and runtime | PARTIALLY IMPLEMENTED | **REAL-ENGINE VERIFIED:** Xray accepted one generated config, rejected two invalid configs, and performed a nested SOCKS application exchange via fake peers in an isolated loopback-only namespace. [Research run](https://github.com/aghorbani84/Veyra/actions/runs/50650780888). This is not a real exit or egress. The application now supports parser validation of its narrow profile against a checksum-verified binary; [Official Xray accepted this application CLI path](https://github.com/aghorbani84/Veyra/actions/runs/50653262525); parser acceptance alone is not readiness. |
| Aether registration and readiness | PARTIALLY IMPLEMENTED | **FAKE-PROCESS VERIFIED:** opt-in Linux x86_64 registration stages the exact checksum-matching v2.5.0 executable and invokes its registration mode in a private directory. **REAL-ENGINE VERIFIED, negative only:** [run 50652505696](https://github.com/aghorbani84/Veyra/actions/runs/50652505696) staged official Aether and observed registration failure without an identity in a loopback-only namespace. Real online registration not yet verified. [Run 50653439434](https://github.com/aghorbani84/Veyra/actions/runs/50653439434) also observed official Aether bind before identity creation and withhold the SOCKS handshake while its API was unavailable. No tunnel, transport, chain or protection is established. See [test instructions](docs/testing/README.md#aether-registration) for important limitations. |
| Full Aether → Xray chain and egress | BLOCKED | No controlled, credentialed exit and independently observable destination are available, and a complete end-to-end harness is not implemented. No real Aether chain, independent egress, leak test or real failure/recovery evidence. |
| Local application proxy | NOT IMPLEMENTED | Veyra exposes no proxy. The existing SOCKS probe is a client; the isolated Xray listener is test-only. |
| Direct-child supervision | PARTIALLY IMPLEMENTED | **FAKE-PROCESS VERIFIED:** lifecycle, ordered dependent teardown, bounded direct-child waits, cancellation, nonzero exits and background polling worker. No real engine readiness, graceful shutdown, process-tree, crash cleanup or production launch integration. |
| Chain state and recovery | PARTIALLY IMPLEMENTED | **UNIT VERIFIED / FAKE-PROCESS VERIFIED:** stale model evidence and direct fixture failures tested. Readiness is caller asserted; pair monitor cannot promote to `Connected`. No actual chain verifier, retries or evidence-bound recovery. |
| Profiles and secrets | PARTIALLY IMPLEMENTED | **UNIT VERIFIED:** bounded version-1 non-secret prototype profile and read-only CLI syntax checker; Linux can also validate the rendered profile with official Xray. Not arbitrary Xray JSON, credentials, persistence, migration, OS secret storage or race-resistant import. |
| Candidate selection | PARTIALLY IMPLEMENTED | **UNIT VERIFIED:** bookkeeping only; no real bounded workers, end-to-end probes, timestamps or verified candidate promotion. |
| Linux system-wide routing and kill switch | NOT IMPLEMENTED | No TUN, routes, firewall, DNS changes, privileged helper, rollback or OS-network verification. |
| Windows networking and process trees | NOT IMPLEMENTED | No TUN/WFP, Job Objects, protected routing, installer or device validation. Windows build/test CI is not device-network proof. |
| DNS, IPv6 and leakage | BLOCKED | No real-chain DNS/IPv6 packet capture, OS leak test or independent egress. Fake SOCKS tests and source inspection are insufficient. |
| Dioxus desktop UI | NOT IMPLEMENTED | Current binary is a development status/profile-check CLI. No frontend or UI tests. |
| Packaging and release | NOT IMPLEMENTED | No packages, installer, SBOM, signing, automatic release or release candidate. No third-party binary is bundled. |
| CI | COMPLETE AND VERIFIED | **UNIT VERIFIED / FAKE-PROCESS VERIFIED:** [Linux and Windows CI for `0b11abe`](https://github.com/aghorbani84/Veyra/actions/runs/50653580432) passed fmt, all-target check, tests, Clippy and release builds. A [separate real-engine research workflow](https://github.com/aghorbani84/Veyra/actions/runs/50653580424) passed the application parser, isolated Xray exchange and isolated Aether negative tests. Subsequent commits require their own CI run. |

## Local checks

On Linux x86_64 with Rust 1.95.0 and Cargo 1.95.0: `cargo check --workspace
--all-targets`, `cargo test --workspace --locked` (71 passed, seven opt-in
real-engine tests ignored), and `cargo build --workspace --release` passed. Local
`cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D
warnings` returned exit 101 because pinned rustfmt/Clippy were unavailable; the
corresponding checks passed on the pinned GitHub CI revision linked above.

Verification labels are scoped to the described operation. **END-TO-END
VERIFIED**, **OS-NETWORK VERIFIED**, and **WINDOWS-DEVICE VERIFIED** have not
been achieved. See [test evidence](docs/testing/README.md),
[Linux architecture](docs/architecture/LINUX_DATA_PLANE.md),
[threat model](docs/security/THREAT_MODEL.md) and
[troubleshooting](docs/TROUBLESHOOTING.md).
