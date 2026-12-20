# Linux data-plane troubleshooting

Veyra currently prints a development status only. It does **not** start Aether
or Xray, run a SOCKS server, route application traffic, or protect traffic.
Do not use the experimental pair supervisor to run actual cores or treat its
caller-supplied readiness assertions as proof of a working tunnel.

- **Core not found / inaccessible:** no cores are bundled or installed by Veyra.
  Sandbox requests redirect to an unreachable release-asset host; a separate
  GitHub-hosted research workflow acquired official archives temporarily and
  checked their published hashes. No signature or redistribution authorization
  was established. See the [license audit](security/THIRD_PARTY_LICENSE_AUDIT.md).
- **Xray config test blocked:** it is ignored in ordinary tests. To opt in, first
  independently obtain the exact official binary and verify its archive as
  described in [Xray validation](architecture/XRAY_CONFIGURATION_VALIDATION.md).
  The test checks the recorded executable hash and fails when prerequisites are
  missing; parser success does not permit exposing an unverified listener.
- **Port conflict:** an existing listener may belong to another local process.
  Listening does not prove Aether readiness or endpoint ownership. The renderer
  rejects equal local ports but neither reserves nor validates ownership.
- **DNS or IPv6:** neither has been validated through a real chain. Local DNS,
  bootstrap, and unexpected Xray resolution can bypass the intended path.
- **Startup / shutdown:** the experimental supervisor handles only direct test
  children, by polling and force-killing. An optional worker polls direct-child
  state; it does not manage descendants, issue graceful signals, establish real
  readiness, or guarantee
  cleanup after parent crash. Standard output and error from managed children
  are intentionally discarded and not available for troubleshooting.
- **Missing tools:** if local `cargo fmt` or `cargo clippy` reports `no such
  command`, install the pinned components using official Rust distribution
  channels. The sandbox's official Rust host is inaccessible; the tested branch
  revision passed both checks in native CI.

Do not post configuration, authentication URLs, keys, WARP identities, or
unredacted engine logs to public issues.

- **Profile rejected:** `--check-profile` only accepts the non-secret, numeric
  version-1 prototype format documented in the README. It is not a general
  Xray JSON importer or credential store. Its read-only path checks are not
  race-resistant against a malicious local process.
