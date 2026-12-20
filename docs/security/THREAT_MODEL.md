# Threat model and current security boundaries

**Current status:** Veyra does not start either network engine, configure routes,
or protect traffic. None of the desired network protections below is established
by the current application. This is an engineering model, not an audit.

## Assets, actors and boundaries

Assets: application traffic and destination metadata; DNS queries; user exit
credentials and WARP identities; availability and integrity of host network
configuration; engine binaries and update artifacts; local control and logs.

An attacker may control a remote endpoint, imported input or process output; an
unprivileged local user may try to access loopback listeners, race paths or
impersonate a helper. A malicious administrator, kernel, same-user process able
to replace files, compromised official release account, or network provider
able to observe traffic is outside current protection guarantees. The planned
boundaries are app ↔ local proxy ↔ engines ↔ WARP/exit; app ↔ OS privileged
helper; and release publishers ↔ downloaded executables.

## Threats, current evidence and outstanding mitigation

| Threat | Current controls/evidence | Residual risk / work required |
|---|---|---|
| DNS leaks and IPv6 leaks | Probe forwards a domain to a fake SOCKS peer; sample config uses `AsIs`. | Application, bootstrap, engine and OS traffic are not captured; no DNS, IPv6 or system-wide leak protection exists. |
| Direct fallback | Fake probe never dials the target. Official Xray test exchanged bytes via fake peers in a loopback-only namespace. | No actual Aether or packet-level fail-closed test; the real exit path and fallback remain unverified. |
| Engine crash and orphan descendants | Direct-child tests and a background polling monitor stop the other direct fixture. | Aether can spawn helpers. No process-group/job ownership, graceful shutdown, parent-crash cleanup, production readiness or real-core monitoring. |
| Malformed profile / config | The prototype profile parser bounds input, rejects unknown/duplicate fields and credentials, and CLI does not echo input. Xray rejected invalid config in its parser and accepted the narrow profile through the CLI. On Linux the final component is opened without following symlinks and in nonblocking mode before checking its type. | No general Xray profile importer, OS secret store, protection against ancestor or same-user races, secure credential handling or arbitrary-config safety proof. |
| Compromised helper / IPC spoofing | No privileged helper or control IPC is implemented. | Authenticate callers, constrain operations and lengths, prevent replay and avoid shell execution before adding one. |
| Local proxy exposure | Current app exposes no listener; test listeners are confined to an isolated namespace. | Future loopback listeners are accessible to local users unless access control is designed and tested. |
| Config/credential disclosure and log leakage | Profile format cannot carry credentials; child stdout/stderr is discarded. | Imported real profiles and engine logs could contain secrets; redacted bounded diagnostics and OS-backed secret storage are absent. |
| Update or dependency tampering | Official release archive checksums matched upstream-published files and API metadata on a hosted runner. | No signature verified; same-publisher checksums are not independent publisher authentication. No automatic updater or full SBOM/license audit. |
| Partial startup, firewall/route install or rollback crash | Current app makes no host network changes. | No TUN, firewall, transactional ownership, kill switch, crash recovery or safe restoration is implemented. Do not add persistent changes without isolated tests and a recovery path. |
| Untrusted archives | Workflow uses fixed official release names and hashes before extraction. | No general secure downloader, arbitrary archive sandbox, or distribution approval. |

No mock, state transition, SOCKS handshake, parser pass, or process liveness
check establishes a protected connection. Tests and evidence are indexed in
[testing](../testing/README.md) and [implementation status](../../IMPLEMENTATION_STATUS.md).
