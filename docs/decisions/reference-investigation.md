# Reference investigation and open decisions

Snapshot examined: [WayOut](https://github.com/justVisiting992/WayOut) commit
`05c42a86c4c2b9dfb953c0f1362aa1511c222e24b8e22598eb354a88c71b9ea6`,
2026-12-20. Read the main architecture descriptions, Windows status and
constants, and representative engine, selection, health, and platform source.
The inventory was surveyed, **not every file was audited line by line**. The
remaining Android service, proxy parser, helper, tests, build workflow, Persian
README, announcements, and individual license texts need detailed review before
implementing the corresponding integrations.

## Evidence, not claims

- WayOut's Android documentation describes MASQUE entry followed by an exit,
  checked-first selection, H2/H3-STUN, meaningful received traffic, and a kill
  switch. Those are upstream descriptions, not independently reproduced tests.
- `windows/brain-constants.json` provides reference baselines: batch 15, spares
  4, country-list minimum 10, RX learning 4096 bytes, cluster minimum 5.
  These are centralized in `veyra-selection::Policy`; they require calibration.
- `windows/M6-STATUS.md` says Windows source had not compiled or run on Windows;
  Windows proof, actual routing, WFP, device tests and safe restoration remain
  outstanding. Its engineering claims are hypotheses for Veyra, not proof.
- The reference Windows chain config uses Xray `dialerProxy` and a secondary
  authenticated loopback inbound. It warns that Aether upstream authentication
  and Windows physical-interface binding still need device proof. This design
  has non-obvious cycles and a potentially dangerous direct-egress secondary;
  do not copy or enable it without a concrete threat model and route tests.
- Aether has an unauthenticated local SOCKS endpoint. Local-user access and
  upstream-loopback exposure must be explicitly contained and tested.
- The WayOut Android pins are for Android archives, not desktop binaries; they
  must not be repurposed as Linux/Windows hash pins.

## Upstream snapshot

- [`patterniha/Aether` v2.5.2](https://github.com/patterniha/Aether/releases/tag/v2.5.2)
  lists Linux x86_64 and Windows x86_64 archives and declares AGPL-3.0. Its
  README describes MASQUE H2/H3, STUN, SNI and upstream proxies. Actual CLI
  behavior, license obligations of each selected build, credential handling,
  identity storage, and desktop binary hashes remain to be verified. No core is
  downloaded or bundled by Veyra.
- [`XTLS/Xray-core` v26.11.9](https://github.com/XTLS/Xray-core/releases/tag/v26.11.9)
  is listed as MPL-2.0. Its actual chaining semantics, protocol parsing,
  version-specific configuration and transitive notices need verification.
- [Dioxus v0.7.12](https://github.com/DioxusLabs/dioxus/releases/tag/v0.7.12)
  was the latest stable GitHub release observed on 2026-12-20. The desktop
  renderer requires a platform webview. No Dioxus dependency is added yet:
  native prerequisites, exact API, CLI compatibility and transitive licensing
  remain to be checked before integrating it.

## Next gates

1. Audit the remaining reference components and pin exact official releases,
   per-platform SHA-256 hashes, and corresponding license inventories.
2. Prove a version-specific chain with isolated fake cores and deterministic
   SOCKS tests, then actual cores with observed network paths. Reject unknown
   or unverified routing shapes; never fall back to direct.
3. Add process supervision, cancellation and real evidence producers; do not
   allow UI-created booleans to stand in for chain-bound observations.
4. Implement privileged platform mechanisms with snapshots and crash recovery;
   validate them on real devices before enabling or packaging tunnel mode.
