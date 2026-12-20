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
| Aether v2.5.0 release; source HEAD `7c37ea5` | [CluvexStudio/Aether](https://github.com/CluvexStudio/Aether); contributors, exact notices TBD | AGPL-3.0-only; preserve copyright/license and source/network-use obligations as applicable. Release features and included third-party code add notices. | The official release archive checksum matched on a temporary runner; complete per-target notices and redistribution remain **not approved**. |
| Xray-core v26.11.9 release; source HEAD `8822721` | [XTLS/Xray-core](https://github.com/XTLS/Xray-core); contributors | MPL-2.0, file-level covered-source and modification/notice requirements, patent grant subject to its terms. Transitive binary contents TBD. | The official release archive checksum matched on a temporary runner; full per-target notice audit remains **not approved**. |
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
   limits, SHA-256 and architecture. Release archive hashes were checked on a temporary runner, but they are not
   signature authentication or approval to redistribute. Do not infer desktop rights from Android notices.
2. Generate an SBOM and complete copyright, source/offer, notices, licenses,
   modification records and patent review for every bundled artifact.
3. Install and run a pinned cargo-deny or equivalent against the full lockfile,
   and record advisory/ban/source/license outcomes. It is not installed here;
   registry access is unavailable in this sandbox. The current workspace has
   no external Cargo packages, but that is not a substitute for an audit.
4. Treat Wintun as a separate unresolved distribution and GPL compatibility
   gate. Do not bundle until the exact use and terms are reviewed.

## Previous Linux release metadata (subsequently checked on a runner)

GitHub's official release API reported these archive digests on 2026-12-20:

- Aether v2.5.0 `aether-linux-x86_64.tar.gz`, SHA-256
  `9568f2a608bc8807edd8e9730199905748b45cf4751d460570fa99045db74ca3`.
- Xray v26.11.9 `Xray-linux-64.zip`, SHA-256
  `b651f7e1d9966ee2c1b1ee1bf8b52c72771824d3065dce96bbc8bcc19ed95f82`.

The sandbox could not retrieve release bytes. The subsequent runner measured
matching archive hashes and found the bundled notice files listed below. A
complete binary distribution/license inventory remains open; no redistribution
is approved.

## Milestone 3: temporary official release acquisition

[Research run 50648048963](https://github.com/aghorbani84/Veyra/actions/runs/50648048963)
on an official Ubuntu GitHub-hosted runner downloaded the following official
release assets over HTTPS, then compared archive SHA-256 against both the GitHub
API asset digest and the accompanying upstream checksum file. These two sources
are associated with the same upstream release and are not independent
publisher signatures. **No signature was verified.** The runner removed the
assets after testing; none is checked into this repository.

| Official release asset, Linux x86_64 | Measured SHA-256 |
|---|---|
| [Aether v2.5.0 `aether-linux-x86_64.tar.gz`](https://github.com/CluvexStudio/Aether/releases/tag/v2.5.0) | `9568f2a608bc8807edd8e9730199905748b45cf4751d460570fa99045db74ca3` |
| Aether `aether-linux-x86_64.tar.gz.sha256` | `7e415152be74a767ba5ad51650d5cc42124d0fef4555f1e8e1e33e78136994cc` |
| [Xray v26.11.9 `Xray-linux-64.zip`](https://github.com/XTLS/Xray-core/releases/tag/v26.11.9) | `b651f7e1d9966ee2c1b1ee1bf8b52c72771824d3065dce96bbc8bcc19ed95f82` |
| Xray `Xray-linux-64.zip.dgst` | `3f691231a7faed9c1c8491dbb4ebee1b4b5cf88410234ad9d885e459f861615d` |

Measured extracted executables: Aether `aether`
`8b366350973bcc69608cd3fa784cf49e720b11b256b39a7a7e48734afadda968`, Xray
`xray` `e87bce586acdb9136aa5b1f1d9c8db9f1ea1d145b6d86368c7f6f662f9f6a66d`;
Aether helper `pt/lyrebird`
`9a593a3dc9e02ad8110bf8df7c46b5e8a04566419fe8c2c6008e6d10b4b17b2a`,
`pt/psiphon-tunnel-core`
`0ffe5cf61bb12bf14310c1dd24ba6af0b15475baf52291121af793508129484f`.
Executable permission checks and `aether --version` / `xray version` succeeded.
Aether was a dynamic ELF requiring the loader, `libstdc++.so.6`, `libgcc_s.so.1`,
`libm.so.6`, and `libc.so.6` on that runner. Xray was a statically linked ELF.
This does not establish compatibility with every Linux distribution.

The Aether archive includes its AGPL license text and separate Lyrebird/Psiphon
licenses and third-party notices; Xray's includes an MPL license, `geoip.dat`,
`geosite.dat` and README. Presence of notices is not a completed license audit.
The exact included dependency versions, geodata terms, compatibility, source
availability obligations, and redistribution rights still require review;
source licenses alone do not authorize assuming all binary contents are covered.
Do not bundle or distribute these artifacts until that review is complete.
