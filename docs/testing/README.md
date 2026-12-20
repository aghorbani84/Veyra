# Verification levels and test instructions

- **UNIT VERIFIED**: pure logic on named inputs, not network behavior.
- **FAKE-PROCESS VERIFIED**: subprocess or fake-peer fixtures only.
- **REAL-ENGINE VERIFIED**: an actual named engine executable was exercised;
  the particular operation and peer type must be stated.
- **END-TO-END VERIFIED**: controlled actual entry, exit, destination and
  independently observed egress. **Not achieved.**
- **OS-NETWORK VERIFIED**: actual routes, firewall, DNS and interface behavior
  in a controlled OS. **Not achieved.**
- **WINDOWS-DEVICE VERIFIED**: behavior on a real Windows device/VM. **Not achieved.**

Normal checks use `cargo test --workspace --locked`. On Linux, the official
Xray tests are ignored by default: absence of an official binary or isolated
network namespace must not become a passing test. The official-engine workflow
retrieves checksum-matching official releases and explicitly runs them on a
GitHub-hosted runner. It sets up an isolated Linux network namespace with only
loopback; no host routes, DNS or firewall are changed. The test then runs the
official Xray binary with a temporary `0600` config, the existing probe as a
SOCKS client, and fake entry and exit SOCKS peers. It checks both nested SOCKS
requests and request/response bytes; a second exchange fails once the fake
entry is gone. The process guard kills/reaps Xray in normal test cleanup.

[Run 50650451317](https://github.com/aghorbani84/Veyra/actions/runs/50650451317)
passed this test using Xray v26.11.9. This gives **REAL-ENGINE VERIFIED** for
that narrow Xray-to-fake-peer exchange, not for Aether, remote egress, DNS leak
prevention, network isolation under hostile kernel conditions or all failure
modes. The namespace check inspects `/proc/net/dev`, `/proc/net/route` and
`/proc/net/ipv6_route`; it is not a packet capture or firewall audit. The test
uses the nominal IP `8.8.8.8` only as a value checked by the fake entry; it does
not deliberately dial that address. A future complete harness still needs a
user-controlled actual exit and independent destination/egress observation.

The latest branch CI result and local tool limitations are recorded in
[implementation status](../../IMPLEMENTATION_STATUS.md). Never run privileged
host-network tests against a developer's routes, DNS, firewall or TUN device.

## Aether registration

On Linux x86_64 only, `veyra --register-aether ABS_BINARY NEW_ABS_DIRECTORY`
is an **experimental opt-in** operation that contacts Cloudflare's WARP
registration service, creates an identity, and writes credentials to the new
directory. It starts no tunnel, proxy, or chain and confers no protection.
There is no real-service success evidence yet. Check the service's applicable
terms and choose a private, trusted local parent directory before running it.
Do not use a privileged account or network-mounted/shared directories.

The adapter copies a regular non-symlink input to a new 0700 directory, checks
its SHA-256 against the exact Aether v2.5.0 Linux x86_64 executable measured
from the upstream checksum-matching release archive, verifies `--version`, and
runs upstream `--register masque --masque-config ...`. Hashing depends on the
trusted local `/usr/bin/sha256sum`. The original upstream archive and its
checksum matched; no publisher signature was checked. No engine is downloaded
or redistributed by this command. The child environment is cleared, the
upstream output is discarded, the identity must be a nonempty regular file
with mode at most 0600, and it is never printed. Same-user attacks, hostile
parent path races, ACLs, backups and other local access are not prevented.

The operation has a maximum 120-second polling deadline (filesystem and kernel
operations can block beyond it). Cancellation and timeout force-kill the direct
child, not its descendants. The CLI has no signal-handler integration and
cannot guarantee cleanup on termination or parent crash. Neither graceful
process-tree shutdown nor erasure of secrets is guaranteed. On failure the
new directory, possibly containing partial credentials, is deliberately left
for the caller to inspect and remove securely. Never upload it or add it to Git.
The API can receive a cancellation flag; the CLI currently cannot.

Fixture tests cover checksum and version rejection, environment isolation,
private file permissions, missing/symlink identity, timeout and direct-child
cancellation; they do not contact the actual service. The research workflow also
attempts a negative registration test with official Aether in a loopback-only
network namespace. [Run 50652505696](https://github.com/aghorbani84/Veyra/actions/runs/50652505696) passed: the verified binary's registration process exited without an identity in an isolated namespace. This is a negative test, not evidence that online registration succeeds. To explicitly run the
ignored real-service registration test on a disposable Linux machine with an
independently obtained official binary and a **nonexistent**, private-parent
identity directory:

```sh
VEYRA_ALLOW_REAL_AETHER_REGISTRATION=yes \
VEYRA_AETHER_BIN=/absolute/path/to/aether \
VEYRA_AETHER_IDENTITY_DIR=/absolute/private/parent/new-identity \
cargo test --locked -p veyra-engine --test aether_official_registration -- \
  --ignored --exact official_aether_registers_masque_identity
```

The manual official-engine workflow also exposes a `register_aether` boolean,
default false. Enabling it creates a disposable identity on the runner and
removes the research directory in its cleanup step; it must not be enabled
without the operator's deliberate consent. No registration runs on ordinary
pushes. A passing registration test would prove registration only, not a tunnel
or independent final egress.

## Application Xray profile validation

The Linux x86_64 CLI `--check-xray-profile PROFILE ABS_XRAY` parses the strict
non-secret profile, stages the exact checksum-matching v26.11.9 Linux binary in
a private temporary directory, verifies its version, renders a fixed-shape
configuration, and runs `xray run -test -c` with a cleared environment. The
config is created mode 0600 and its contents and engine output are not logged.
Cleanup is best effort: crash cleanup and hostile same-user or temporary-parent
races are not prevented. A hash is not a publisher signature. This is a parser
check, not a running proxy or evidence of protected egress. The official-engine
workflow runs both the library and CLI checks on push and pull request; [run
50653262525](https://github.com/aghorbani84/Veyra/actions/runs/50653262525)
passed both with official Xray. Online Aether registration remains explicitly
opt-in.

### Aether listener versus transport

[Run 50653439434](https://github.com/aghorbani84/Veyra/actions/runs/50653439434)
started the checksum-matching official Aether v2.5.0 in an isolated
loopback-only namespace, with a local unresponsive API and no identity. Its SOCKS
TCP listener opened, but a SOCKS handshake did not complete during the bounded
observation and no identity was created. This confirms a listening port is not
tunnel readiness in that scenario. It is not a successful registration, a WARP
transport test, an authenticated response, or independent egress evidence.
