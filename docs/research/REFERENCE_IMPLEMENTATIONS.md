# Reference implementations — initial source inspection

This is a **partial engineering investigation**, not a complete audit or legal
opinion. Paths refer to the specific inspected commits below, not necessarily
the releases proposed for integration. No third-party application source was
copied into Veyra. All integration and redistribution decisions remain open.

| Veyra module | Reference and inspected source | Mechanism and decision | License |
|---|---|---|---|
| Entry | [Aether `7c37ea5`](https://github.com/CluvexStudio/Aether/tree/7c37ea50b6c6e729772a449b53c22b53cbc03511/aether/src): `cli.rs`, `lib.rs`, `upstream.rs`, `socks.rs`, `masque.rs`, `masque_h2.rs` | Candidate separate process; library `run_with` also exists, but process integration avoids adopting global settings/lifecycle directly. Upstream supports a SOCKS user/password, but source inspection is not a Windows device test. | AGPL-3.0-only |
| Exit | [Xray `8822721`](https://github.com/XTLS/Xray-core/tree/8822721443495f2e03a5eb468924d522b87d6b7d): `transport/internet/dialer.go`, `infra/conf/xray.go`, `main/run.go`, `main/run_test.go` | `streamSettings.sockopt.dialerProxy` redirects to a named outbound; missing handler returns error. `run -test` validates config. No generated Veyra config or end-to-end proof yet; DNS resolution before dialer routing requires careful audit. | MPL-2.0 |
| Chain and selection | [WayOut `98959aa`](https://github.com/justVisiting992/WayOut/tree/98959aae19771e0b698ded1c23e343a631e2efa6f48b8389067e24bc4abc00c6): `windows/src/WayOut.Engine/ChainConfig.cs`, `CheckedFirstSelection.cs`, `windows/src/WayOut.Core/DeadMemoryGuard.cs`, `windows/M6-STATUS.md` | Checked-first and outage ideas inform independent batch bookkeeping. Its dual-inbound shape has an authenticated direct secondary; do not deploy before validating topology, authorization, DNS and real traffic. M6 explicitly says Windows has not run on a device. | AGPL-3.0; that chain file identifies GPL-3.0 PattN adaptations |
| Firewall lifecycle | [Mullvad `08618b4`](https://github.com/mullvad/mullvadvpn-app/tree/08618b4407b05afb4e7dc5bf6361171505aef56d): `talpid-core/src/firewall/linux.rs`, `talpid-core/src/firewall/windows/mod.rs`, `mullvad-daemon/src/early_boot_firewall.rs`, `talpid-core/src/tunnel_state_machine/` | Separate firewall policy and tunnel lifecycle; early boot chooses blocked policy. Study failure/recovery rather than copying code. Full system-specific audit and licensing decision owed. | GPL-3.0 family; inspect component headers before any reuse |
| WFP | [wfp-rs `bcf7a0c`](https://github.com/mullvad/wfp-rs/tree/bcf7a0c20b40bb002d1dcf54f78fe5526f035f30): `src/engine.rs`, `src/transaction.rs`, `examples/basic_usage.rs`, `tests/integration.rs` | Transactions abort on drop; dynamic sessions remove filters on session close. Dynamic cleanup alone cannot meet a persistent crash kill switch. Privileged integration tests are feature-gated/ignored by default. Candidate only. | MIT OR Apache-2.0 |
| TUN | [tun-rs `dfb5aeb`](https://github.com/tun-rs/tun-rs/tree/dfb5aeb8f70afc9fee6702568cbc02d66e3ae753): `src/platform/linux/device.rs`, `src/platform/windows/device.rs`, `src/async_device/unix/tokio.rs` | Device abstraction and async packet I/O; Windows uses Wintun. Provides neither forwarding nor a kill switch. Candidate v2.8.21, not integrated or device-tested. | Apache-2.0 |
| Linux routes | [rtnetlink `aef95e9`](https://github.com/rust-netlink/rtnetlink/tree/aef95e9c18ece96622bd6718a1af74cd0a42c0cf): `src/route/add.rs`, `src/route/del.rs`, `examples/add_route.rs` | Async Netlink request/response. Inspected HEAD is `1.0.0-rc2`, not a selected stable dependency. Must snapshot and restore only owned routes. | MIT |
| Windows driver | [Wintun `ec0a6b9`](https://github.com/WireGuard/wintun/tree/ec0a6b98456fe1ba52567bb2add4bbf5f64315a1): `api/wintun.h`, `api/adapter.c`, `api/session.c`, `COPYING`, `prebuilt-binaries-license.txt` | Source and prebuilt DLL have different terms; legal and distribution review is required before selecting a specific asset. No DLL is included. | GPL-2.0 source; separate prebuilt terms |
| Windows proxy | [PattN `e271955`](https://github.com/patterniha/PattN/tree/e271955d7f1f4efbed06338483080060d69174a1): `v2rayN/ServiceLib/Handler/SysProxy/ProxySettingWindows.cs` | Calls WinINET per connection and enumerates RAS; understand restore and error behavior independently, do not adopt its fallback as an exact snapshot/restore guarantee. | GPL-3.0 family; inspect file provenance before any reuse |
| Desktop | [Dioxus `2f6dc6f`](https://github.com/DioxusLabs/dioxus/tree/2f6dc6f6e2e9f166b36948c461da6a5ae1c7a21a): `packages/desktop/src/lib.rs`, `packages/desktop/Cargo.toml`, `examples/07-fullstack/desktop/src/main.rs` | WebView desktop, reexports window/tray integration. Inspected HEAD is not the requested pinned v0.7.12; verify that tag and native WebKitGTK/WebView2 dependencies before integration. | MIT OR Apache-2.0 |

## Cross-cutting failure and performance considerations

- Aether's local SOCKS listener is not an authenticated boundary. Any future
  direct-egress secondary listener must not become a local bypass. Supplying
  secrets through CLI arguments can disclose them; the final process interface
  and redaction need review. Repeated core spawning and scans need budgets.
- SOCKS success by itself can be fabricated by a proxy; Veyra's new probe checks
  only bytes on its caller-provided local socket. It neither authenticates an
  endpoint nor proves chain configuration, OS DNS, routing, country, or leaks.
- The checked-first batch model emits cancellation requests immediately but does
  not run or join tasks; callers must do both before reusing resources. It does
  not yet schedule separate spare probes. Country-unknown means data was observed
  but not that a country was verified.
- Windows device integration, UAC handling, firewall persistence, route/DNS and
  proxy restoration require real Windows tests. Linux route/nftables isolation,
  DNS and crash recovery similarly require privileged device tests.
- Native libraries can add runtime, memory, FFI and transitive dependency cost;
  none has been benchmarked here. Dependency/license/security audits and actual
  platform benchmarks precede adoption. See the adjacent license audit.

## Linux data-plane release-source follow-up

Source checked at Aether **v2.5.0** commit `88393a60b4976f334446ce59f125fa7426fa4ec7`,
Xray **v26.11.9** commit `676eaf66f8f05d4d558ee7a74b4736623d3feeb9`, and
WayOut commit `3743357d9952557d38b6db4422e6cff3e5b550e91e9fabf06393b10f0f48bb34`.
See [Linux data plane](../architecture/LINUX_DATA_PLANE.md) for socket ordering,
resolution hazards, source paths, and explicit unverified claims. At that earlier inspection no real core executable had been downloaded or run.
The subsequent temporary GitHub-hosted runner acquisition and parser test are
documented below; source inspection does not prove network behavior.

## Milestone 3: upstream assets and process model

On 2026-12-20 the official GitHub APIs still listed Aether v2.5.0 and Xray
v26.11.9 as latest. They remain research targets, not a proven compatible pair.
Both official API asset endpoints redirect to `release-assets.githubusercontent.com`,
which fails with EOF from the sandbox; no local release assets were acquired.
Instead, [GitHub-hosted research run 50648048963](https://github.com/aghorbani84/Veyra/actions/runs/50648048963)
downloaded the official Linux x86_64 archives and their checksum files, compared
them to the API digests and checksums, inspected the executable files and ran
Xray's config parser. Assets were removed from that runner, not retained or
committed. The checksums and limitations are recorded in the license audit.
No signature was verified. No claim of authenticated publisher identity is made.

Aether's [documented build](https://github.com/CluvexStudio/Aether/blob/88393a60b4976f334446ce59f125fa7426fa4ec7/README.md)
uses `cargo build --release` from `aether/`; the tagged source has substantial
native and Rust dependencies and this sandbox cannot access `index.crates.io`
or `static.rust-lang.org`. Xray's tagged `go.mod` requires Go 1.27 plus its
module dependency graph; Go is not locally installed. A source build would not
be the same artifact as the official release binary, and was not attempted.

The Aether archive contains optional `pt/lyrebird` and `pt/psiphon-tunnel-core`;
its tagged `aether/src/bridges.rs` and `psiphon.rs` contain child-process
launches. Xray's `proxy/tun/tun_linux.go` also invokes subprocesses for TUN,
which is outside this scope. Those observations rule out a blanket no-descendant
claim. `PairSupervisor` is direct-child only and is not suitable for these cores.
Aether may bind a SOCKS listener before the tunnel is serving it; a socket
accept or process liveness does not establish tunnel readiness.
