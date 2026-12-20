# Third-party license audit — preliminary, not legal advice

No third-party native core, desktop framework, Wintun DLL, or other external
Cargo dependency is currently shipped. `Cargo.lock` contains only workspace
packages. The reference projects below are **research candidates**, not approved
bundles. Copyright attribution must be completed from the exact source and
binary notice inventories before any distribution. Legal compatibility, patent
terms, and distribution rights require review of the actual dependency graph,
features, artifacts, and applicable agreements. This table is not approval.

| Candidate / inspected version | Owner / source | License and key obligations | Bundling and legal status |
|---|---|---|---|
| Aether v2.5.0 release; source HEAD `7c37ea5` | [CluvexStudio/Aether](https://github.com/CluvexStudio/Aether); contributors, exact notices TBD | AGPL-3.0-only; preserve copyright/license and source/network-use obligations as applicable. Release features and included third-party code add notices. | No binary hash, provenance or complete per-target notices verified; **not approved**. |
| Xray-core v26.11.9 release; source HEAD `8822721` | [XTLS/Xray-core](https://github.com/XTLS/Xray-core); contributors | MPL-2.0, file-level covered-source and modification/notice requirements, patent grant subject to its terms. Transitive binary contents TBD. | No binary hash or per-target notice audit; **not approved**. |
| WayOut `98959aa` | [justVisiting992/WayOut](https://github.com/justVisiting992/WayOut); contributors | AGPL-3.0; individual adapted files may have additional origin notices, including PattN. Reference concepts only; no application source copied. | Not bundled; any source reuse needs file-by-file provenance and compatibility review. |
| Mullvad `08618b4` | [mullvad/mullvadvpn-app](https://github.com/mullvad/mullvadvpn-app); Mullvad and contributors | GPL-3.0 family; inspect specific headers and `or later` terms. Source/notice requirements if combined or modified. | Architecture reference only; no copying or bundling approved. |
| PattN `e271955` | [patterniha/PattN](https://github.com/patterniha/PattN); contributors, upstream origins TBD | GPL-3.0 family; preserve notices and source obligations if code is reused. | Reference only; exact file provenance and compatibility review owed. |
| tun-rs `2.8.21`, source HEAD `dfb5aeb` | [tun-rs](https://github.com/tun-rs/tun-rs); upstream authors | Apache-2.0; preserve license/NOTICE as applicable, identify modifications; express patent terms apply. | Candidate crate; transitive audit and Windows driver terms outstanding. |
| wfp-rs `0.3.0`, source HEAD `bcf7a0c` | [mullvad/wfp-rs](https://github.com/mullvad/wfp-rs); Mullvad VPN and contributors | MIT OR Apache-2.0; retain selected license/notice; Apache option has express patent terms. | Candidate crate only; transitive audit and Windows device tests outstanding. |
| rtnetlink HEAD `aef95e9`, `1.0.0-rc2` | [rust-netlink/rtnetlink](https://github.com/rust-netlink/rtnetlink); contributors | MIT; preserve copyright and permission notices. | Candidate only; select a maintained stable release, audit transitive crates. |
| Wintun source `ec0a6b9`; prebuilt license at same commit | [WireGuard/wintun](https://github.com/WireGuard/wintun); WireGuard LLC | `COPYING` says GPL v2. Prebuilt DLL has a **separate** license: clause 3(d) restricts redistribution except alongside software using its permitted API, subject to the full agreement. This is not a blanket open-source grant. | Neither source nor DLL approved. Evaluate GPLv2/AGPLv3 compatibility and exact release asset's license, patent terms and redistribution conditions with counsel. |
| Dioxus v0.7.12 release; source HEAD `2f6dc6f` is not that tag | [DioxusLabs/dioxus](https://github.com/DioxusLabs/dioxus); contributors | MIT OR Apache-2.0; retain applicable texts/notices, audit transitive WebView and assets; Apache patent terms apply if selected. | Not included; exact tag, CLI compatibility and platform dependencies require verification. |
| Rust 1.95.0 compiler/std | [rust-lang/rust](https://github.com/rust-lang/rust); Rust contributors | MIT OR Apache-2.0 for relevant components; toolchain and redistributable notices must be assessed. | Build tool, not committed as an artifact. |

## Release gates

1. Select exact official versions and target archives; validate origin, byte
   limits, SHA-256 and architecture. No desktop native core hashes have been
   pinned or verified here. Do not infer desktop rights from Android notices.
2. Generate an SBOM and complete copyright, source/offer, notices, licenses,
   modification records and patent review for every bundled artifact.
3. Install and run a pinned cargo-deny or equivalent against the full lockfile,
   and record advisory/ban/source/license outcomes. It is not installed here;
   registry access is unavailable in this sandbox. The current workspace has
   no external Cargo packages, but that is not a substitute for an audit.
4. Treat Wintun as a separate unresolved distribution and GPL compatibility
   gate. Do not bundle until the exact use and terms are reviewed.

## Linux release metadata observed (not downloaded or verified)

GitHub's official release API reported these archive digests on 2026-12-20:

- Aether v2.5.0 `aether-linux-x86_64.tar.gz`, SHA-256
  `9568f2a608bc8807edd8e9730199905748b45cf4751d460570fa99045db74ca3`.
- Xray v26.11.9 `Xray-linux-64.zip`, SHA-256
  `b651f7e1d9966ee2c1b1ee1bf8b52c72771824d3065dce96bbc8bcc19ed95f82`.

These values are release metadata, **not** hashes measured from downloaded
bytes; they are not verified pins for Veyra. Download attempts failed at the
release-asset redirect, so executable names, per-artifact included notices,
redistribution and hashes have not been checked. No redistribution is approved.
