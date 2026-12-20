# Linux engine-supervision implementation status

Updated 2026-12-20. **Veyra is not a VPN or working proxy and provides no
network protection.** No real chain, real engine supervision, or final egress
has been demonstrated. The current application does not start either core.

| Feature | Status | Evidence and limitations |
|---|---|---|
| Official Aether v2.5.0 artifact | IMPLEMENTED AND VERIFIED | Official Linux x86_64 archive and checksum file downloaded temporarily and matched in [runner 50648048963](https://github.com/aghorbani84/Veyra/actions/runs/50648048963). This status refers only to reproducible published-checksum matching, not a signature or approval to redistribute. No asset retained locally. |
| Official Xray v26.11.9 artifact | IMPLEMENTED AND VERIFIED | Official Linux x86_64 archive and `.dgst` matched on the same runner; binary version and executable digest recorded. No signature was verified and no asset retained. |
| Aether configuration | NOT IMPLEMENTED | `--version` and `--help` ran; no actual Aether configuration was supplied, checked or run. No Aether config-check mode has been established. |
| Xray configuration | PARTIALLY IMPLEMENTED | One rendered sample was accepted and malformed JSON and an invalid protocol were rejected by official Xray `run -test` in the runner. No traffic, ownership, general configuration safety, or bypass testing. |
| Direct-child lifecycle | IMPLEMENTED AND VERIFIED | Linux fake-executable tests exercise start, nonzero exit, bounded wait, cancellation, stop, reaping in normal conditions and discarded output; not production core supervision or a parent-crash guarantee. |
| Process-tree cleanup | NOT IMPLEMENTED | Aether can start helper subprocesses and its archive includes helpers. No process-group, descendant, crash-recovery or descendant-fixture test. Direct-child cleanup cannot guarantee this. |
| Aether supervision | PARTIALLY IMPLEMENTED | Caller-polled generic direct-child pair with deadline, cancellation and dependent teardown; not connected to Aether, and no trusted binary/config/port/readiness checks or continuous monitoring. |
| Xray supervision | PARTIALLY IMPLEMENTED | Same generic pair, Xray parser test separate; no actual launch/readiness or application integration. Managed child output is discarded, not captured for diagnostics. |
| Chain state machine | PARTIALLY IMPLEMENTED | Pair transitions update the existing model for entry-start, failure, cancellation and cleanup; fake tests prove ordering and failure invalidation. Readiness is a caller assertion; no connected transition or verifier is available through the pair. |
| Real chain request and harness | BLOCKED | No controlled remote exit and independently observable destination were supplied; a complete opt-in real-chain harness does not exist. No Aether/Xray tunnel test was run. |
| Final egress | BLOCKED | No end-to-end request or independently observed egress. |
| Aether failure / no fallback | PARTIALLY IMPLEMENTED | Fake entry failure stops the fake exit when polled. Real Aether death, immediate monitoring, traffic behavior and direct-fallback absence are not tested. |
| Xray failure / no fallback | PARTIALLY IMPLEMENTED | Fake exit death stops the fake entry when polled. Real Xray death, traffic behavior and direct-fallback absence are not tested. |
| DNS / IPv6 / UDP | PARTIALLY IMPLEMENTED | Fake SOCKS client tests and source inspection only; actual chain DNS and IPv6 behavior and UDP bypass are not verified. Renderer only configures TCP and IPv4 exit. |
| Application-facing SOCKS | NOT IMPLEMENTED | No Veyra server/listener; the probe is a client for fake peers. |
| Linux CI | IMPLEMENTED AND VERIFIED | [CI 50648324677](https://github.com/aghorbani84/Veyra/actions/runs/50648324677) passed formatting, all-target check, tests, explicit Linux fixtures, Clippy and release build on Linux for commit `8857cfa`; Windows also passed. Subsequent workflow edits require their own run. |

## Local validation and prerequisites

- Rust `1.95.0 (59807616e 2026-04-14)`, Cargo `1.95.0`, Linux x86_64.
- `cargo check --workspace --all-targets`: **PASS**.
- `cargo test --workspace`: **PASS**, 46 tests passed, one opt-in real-Xray
  parser test ignored. Explicitly running that test without `VEYRA_XRAY_BIN`
  returned exit 101 with `BLOCKED`, not a pass. The prior three ignored process
  fixtures were replaced
  with an environment-gated dispatcher: the parent runs it as a normal no-op
  test, while integration tests explicitly launch each fixture mode.
- `cargo build --workspace --release`: **PASS**.
- `cargo fmt --all -- --check`: **BLOCKED locally**, exit 101, `no such command:
  fmt`; `cargo clippy --workspace --all-targets -- -D warnings`: **BLOCKED
  locally**, exit 101, `no such command: clippy`. Pinned 1.95 components were not
  available in the sandbox; both passed on GitHub-hosted CI for `8857cfa`.
- Config checker test against real Xray: **PASS** in the separate runner. Full
  real-engine chain test: **NOT RUN**; complete harness and controlled
  infrastructure are absent. No packet capture or egress observation exists.

See [Xray validation](docs/architecture/XRAY_CONFIGURATION_VALIDATION.md),
[Linux architecture](docs/architecture/LINUX_DATA_PLANE.md),
[license audit](docs/security/THIRD_PARTY_LICENSE_AUDIT.md), and
[troubleshooting](docs/TROUBLESHOOTING.md). Before serving applications, complete
binary distribution review, race-resistant executable/config management,
process-tree and parent-crash cleanup, core-specific readiness, bounded logs,
continuous supervision, controlled chain/egress verification, DNS/IPv6 and
failure tests. Do not interpret a successful config check as permission to run
an unverified proxy.
