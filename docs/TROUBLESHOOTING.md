# Linux data-plane troubleshooting

Veyra currently prints a development status only. It does **not** start Aether
or Xray, run a SOCKS server, route application traffic, or protect traffic.
Do not enable experimental JSON or depend on the process primitive for a VPN.

- **Core not found / inaccessible:** no cores are bundled or installed by Veyra.
  Do not run an unverified executable. Official GitHub release assets redirected
  to a host unavailable in the development sandbox. Verify exact release,
  architecture, SHA-256 and distribution licenses before a future integration.
- **Port conflict:** an existing listener may belong to another local process.
  A listening port alone is not evidence of Aether readiness or endpoint
  ownership. The prototype rejects equal local ports but does not reserve them.
- **Invalid exit/configuration:** the experimental renderer only accepts an IPv4
  public uncredentialed SOCKS endpoint and two distinct nonzero local ports;
  its output has never been validated with `xray run -test` and is not for use.
- **DNS or IPv6:** neither has been validated through a real chain. Local DNS
  queries and unexpected Xray resolution can bypass the intended path; don't
  claim protection based on a successful SOCKS handshake.
- **Startup/recovery or process exit:** no Aether/Xray supervisor is wired up.
  `ManagedChild` tests only single direct children and drops output to avoid
  logging secrets; it cannot diagnose production core failures.
- **Missing tools:** if `cargo fmt` or `cargo clippy` reports `no such command`,
  install the pinned toolchain components using official Rust distribution
  channels. Network restrictions may block the installer.

Do not post config files, authentication URLs, keys, WARP identities, or full
engine logs to public issues.
