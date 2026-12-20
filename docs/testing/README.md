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
