# Linux data-plane implementation status

Updated 2026-12-20. No full chain has been run or proven. **Veyra is not a VPN
or working proxy and provides no network protection.**

| Feature | Status | Evidence | Known limitations |
|---|---|---|---|
| Aether process management | NOT IMPLEMENTED | None | `ManagedChild` handles one generic direct test child; no Aether launcher, verification, readiness, credentials or WARP identity. |
| Xray process management | NOT IMPLEMENTED | None | No Xray launcher or `xray run -test`; generic child does not handle process groups or parent crashes. |
| Aether → Xray transport | PARTIALLY IMPLEMENTED | Tagged upstream source inspection and fixed-shape renderer unit tests | No actual engines, Xray config validation, chain proof, or egress capture. Experimental JSON is not wired to a launcher. |
| Veyra SOCKS5 interface | NOT IMPLEMENTED | None | Existing probe is a SOCKS client, not a server or application-facing proxy. |
| End-to-end request | NOT IMPLEMENTED | Fake loopback SOCKS tests only | No Aether/Xray request. |
| Egress verification | BLOCKED | None | No real engine assets, controlled reachable exit, or observed public egress. |
| DNS behavior | PARTIALLY IMPLEMENTED | Probe forwards domain names to a fake SOCKS server without local resolution | Real application, Aether bootstrap and Xray DNS paths unverified; no leak claim. |
| IPv6 behavior | PARTIALLY IMPLEMENTED | Fake SOCKS reply parser handles IPv6 reply addresses | Prototype exit is IPv4-only; real chain not tested. |
| Fail-closed behavior | PARTIALLY IMPLEMENTED | Probe's unavailable-loopback fake test observes no direct target dial; renderer omits a direct outbound | Does not prove real Xray or application fail-closed behavior, DNS isolation or system-wide leaks. |
| Process recovery | PARTIALLY IMPLEMENTED | Generic single-direct-child exit, cancellation and stop tests | No pair supervisor, SIGTERM, descendant/crash cleanup, restarts or app integration. |
| Candidate selection | PARTIALLY IMPLEMENTED | Pure batch/health decision tests | Not connected to real probes; no verified candidates or spares. |
| Linux CI | IMPLEMENTED — NOT VERIFIED | Existing workflow; previous PR #2 passed Linux and Windows | This branch's CI has not run. |
| Real-engine integration tests | BLOCKED | Official release download attempts fail at `release-assets.githubusercontent.com` redirect | Neither engine was launched, no opt-in real-engine test exists, no WARP network/controlled exit verified. |

## Local validation

- Rust 1.95.0 (`59807616e`), Cargo 1.95.0 (`f2d3ce0bd`), Linux x86_64.
  Workspace's pinned Rust version was not changed. Compiler components were
  hash-checked against independently published manifests before local use.
- `cargo check --workspace --all-targets`: **PASS**.
- `cargo test --workspace`: **PASS**: 19 unit tests and 18 integration tests;
  three ignored tests are subprocess fixtures invoked by the integration tests.
- `cargo build --workspace --release`: **PASS**.
- `cargo fmt --all -- --check`: **NOT RUN**: exit 101, `error: no such command:
  fmt` (pinned Rust 1.95 rustfmt not installed in sandbox).
- `cargo clippy --workspace --all-targets -- -D warnings`: **NOT RUN**: exit 101,
  `error: no such command: clippy` (pinned component not installed).
- Additional non-equivalent checks: rustfmt 1.88 formats changed sources;
  Clippy 1.88 with `--ignore-rust-version` passed. These do not replace pinned
  Rust 1.95 tools or native CI.
- `gh release download v2.5.0 -R CluvexStudio/Aether -p
  aether-linux-x86_64.tar.gz` and `gh release download v26.11.9 -R
  XTLS/Xray-core -p Xray-linux-64.zip`: **BLOCKED** by EOF from the GitHub
  release-asset host. No artifact was obtained or verified. `index.crates.io`
  and `static.rust-lang.org` are also unreachable from this sandbox.

See [Linux data plane](docs/architecture/LINUX_DATA_PLANE.md),
[troubleshooting](docs/TROUBLESHOOTING.md), and the
[license audit](docs/security/THIRD_PARTY_LICENSE_AUDIT.md). Next: obtain and
hash official cores, validate safe config and chain on controlled infrastructure,
then implement authenticated readiness, two-process supervision and real
fail-closed tests before exposing any application listener.
