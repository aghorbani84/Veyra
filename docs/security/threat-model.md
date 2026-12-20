# Initial threat model

## Scope and trust boundaries

Target assets include user traffic, credentials, entry identity, subscription
URLs, OS network settings and availability. Adversaries may control subscription
content, remote servers, core output, downloaded archives, or an unprivileged
local process. A user-authorized administrator/root can bypass local controls.
The present code does not protect these assets.

## Non-negotiable design constraints

- No core or route startup until a closed, inspectable chain is constructed.
  A handshake, listening port, or process spawn is not evidence of data flow.
- Fail closed on missing proof, engine crash, uncertain route, or unsupported
  config. No direct fallback for exit connections. Switching must preserve OS
  protections. Pure-model tests are not network leakage tests.
- GUI remains unprivileged. Helper IPC must authenticate the caller, bound input,
  restrict operations and paths, prevent replay and never execute a shell.
- Secrets stay out of logs and process arguments where possible; use OS-backed
  stores. Aether's unauthenticated local SOCKS listener and its upstream argument
  handling are unresolved local-user risks. Avoid LAN exposure by default.
- Snapshots must be validated and restored conflict-aware after failure or
  restart. No OS state is modified by this foundation.
- Downloads require pinned provenance and hashes, size limits, safe extraction,
  and per-platform license compliance. Updates need integrity and rollback.

## Tests owed

Adversarial fixtures for malicious configs and archives; subprocess exits and
blackholes; real packet capture of IPv4/IPv6/DNS through recovery; concurrent
request and stale-evidence races; helper replay, privilege misuse and crash;
proxy/route/firewall snapshot corruption and external changes. Document test
networks, OS versions and conditions. Never extrapolate mock results to devices.
