# Architecture

## Intended flow (not implemented)

```text
Application -> platform tunnel or local proxy -> Xray exit
            -> Aether WARP MASQUE entry -> Internet
```

Every exit connection must pass through the entry. A protected chain has no
implicit direct fallback. Explicit user bypass rules, if ever implemented, must
be independently visible and must never be used to bypass the exit dial path.
This is a requirement, not a claim about the current project.

## Current dependency boundaries

```text
veyra (status binary) -> veyra-engine -> veyra-domain
veyra-selection (independent pure decisions and batch bookkeeping)
veyra-probe (independent, bounded loopback SOCKS5 byte exchange)
```

The controller models state transitions. An owner must serialize calls. Connect
and disconnect are idempotent; stopping suppresses old events until cleanup;
new attempts and recovery get fresh generations. A monotonically increasing
candidate token prevents mixing proofs from different exit attempts. Process
death removes the modeled connected state. Authenticated chain-bound probes
and OS-network cleanup do not exist yet. The state machine accepts events on trust: it cannot establish their
truth and must not be wired directly to UI-supplied values.

Selection contains pure reference-informed policies, not a scheduler: 15
candidate batch width, four spare slots, 4096 received-byte learning threshold,
10-entry country threshold, and five-candidate outage cluster. Network health
unknown defers a ghost verdict; cancellation cannot condemn candidates; a reset
counter rebases learning; recovery plans deduplicate and cap attempts. These
are baseline defaults and need workload calibration.

## Future platform boundaries

```text
GUI (normal user) -> engine supervisor -> verified child cores
                 -> constrained IPC -> privileged helper -> OS routing/DNS/firewall
```

Neither TUN nor helper is implemented. The Linux design must install and
retain nftables protection before route changes and restore verified snapshots.
The Windows design needs a WFP kill switch, Wintun, and exact proxy restoration.
In both cases restoration must not overwrite later user changes. The helper must
have a minimal authenticated, bounded protocol and no arbitrary command runner.
See [threat model](../security/THREAT_MODEL.md).

## Probe and selection boundaries

`veyra-probe` only dials a caller-selected loopback SOCKS5 socket and sends the
destination name through it without local DNS. It bounds payloads, I/O deadlines
and cancellation checks. It does not authenticate the remote origin or prove
which process owns that socket. A matching byte sequence must never be used by
itself to assert a connected or leak-free chain. Tests include fake loopback
peers and a real Xray executable with fake peers in a loopback-only namespace;
real Aether, egress and OS routes are not tested.

`CheckedBatch` provides immediate first-winner bookkeeping, invalidates late
results and separates country-unknown from proxy failure. A partial batch
cannot produce a failure-classification round. It does not spawn, cancel or
await workers and does not build spares. Its caller must enforce those actions
and supply authenticated chain- and country-bound evidence.
