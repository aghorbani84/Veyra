# Linux application-level data plane — source evidence, not runtime verification

**Status: NOT VERIFIED.** Veyra does not currently start either core or expose
an application SOCKS server. The following is the topology supported by source
inspection, not a packet capture or a claim that Veyra has a functioning chain.

## Intended socket sequence

```text
application
  -> loopback Xray SOCKS inbound (application-facing)
  -> Xray selected exit outbound, e.g. SOCKS/VLESS/etc.
     streamSettings.sockopt.dialerProxy = "aether-entry"
  -> Xray SOCKS outbound "aether-entry" -> loopback Aether SOCKS listener
  -> Aether WARP MASQUE tunnel -> WARP egress
  -> remote exit server (the selected Xray outbound's server)
  -> destination; final public source address is the remote exit's egress
```

Traffic logically traverses **entry before exit**, even though Xray accepts the
application connection first and encodes the exit protocol before the bytes
travel through Aether. The exit server, not the entry, is the final egress. An
Aether tunnel necessarily contacts WARP itself via the physical network; that
is distinct from directly contacting the exit server.

Evidence: WayOut's [`OutboundBuilder.kt`](https://github.com/justVisiting992/WayOut/blob/3743357d9952557d38b6db4422e6cff3e5b550e91e9fabf06393b10f0f48bb34/app/src/main/java/app/wayout/proxy/OutboundBuilder.kt)
stamps `sockopt.dialerProxy` on exit outbounds. In Xray v26.11.9
[`transport/internet/dialer.go`](https://github.com/XTLS/Xray-core/blob/676eaf66f8f05d4d558ee7a74b4736623d3feeb9/transport/internet/dialer.go),
a nonempty `DialerProxy` selects the named outbound handler; a missing handler
returns an error instead of using the system dialer on that branch. Xray's
[`infra/conf/socks.go`](https://github.com/XTLS/Xray-core/blob/676eaf66f8f05d4d558ee7a74b4736623d3feeb9/infra/conf/socks.go)
defines SOCKS inbound and outbound fields. Aether v2.5.0's
[`aether/src/cli.rs`](https://github.com/CluvexStudio/Aether/blob/88393a60b4976f334446ce59f125fa7426fa4ec7/aether/src/cli.rs)
describes `--bind`, `--protocol masque`, `--h2`, `--opener`, `--masque-sni`
and `--config`.

WayOut Windows also describes an **additional** authenticated secondary Xray
inbound for Aether's `--upstream`; that is a separate socket path to direct
transport, not the same meaning as Xray's `dialerProxy`. It has a possible
local bypass if improperly protected, and WayOut's own M6 report leaves its
behavior unverified on Windows. Veyra has not implemented that pattern.

## DNS, UDP, IPv6 and failure

- Application SOCKS domain requests can be passed to the remote exit by a SOCKS
  exit, but applications can resolve names locally before using a proxy. An
  actual Xray configuration must be inspected for all resolver and ECH paths.
  Xray's `DialSystem` can resolve using configured `domainStrategy` or system
  SRV/TXT queries via `addressPortStrategy` **before** its dialer proxy branch;
  using a proxy tag alone is not a DNS leak proof.
- Aether's SOCKS `resolve` uses its tunnel stack for domain requests in the
  normal tunnel path, but its routing settings can select other paths. Aether
  bootstrap, route overrides, application DNS, Xray resolution and exit-side
  DNS are not independently observed here. No DNS-leak claim is made.
- Upstream sources include UDP mechanisms, but end-to-end UDP across an exit,
  Xray and Aether is not proven. The prototype explicitly disables inbound UDP.
  Only an IPv4 numeric exit is represented; IPv6 chain behavior is unverified.
- If either core dies, the intended behavior is to stop accepting traffic and
  close the dependent core; Veyra has not implemented that coordination. The
  existing standalone loopback probe has no direct fallback, but it cannot
  establish which process owns the endpoint or prove a real chain.

## Experimental code only

`ExperimentalSocksChain::render_unverified` emits fixed-shape JSON for a
loopback TCP SOCKS inbound, one IPv4 no-auth SOCKS exit, and a loopback Aether
outbound. It rejects local/private and some special exit addresses and zero or
conflicting local ports; its denylist is not a complete global-address or
endpoint-ownership check. One generated sample was accepted by the official
Xray v26.11.9 config checker, not a security proof or launch authorization; see
[Xray configuration validation](XRAY_CONFIGURATION_VALIDATION.md). A SOCKS
exit without TLS/auth also exposes its onward leg to observation. The profile
checker renders a candidate in memory but does not write a core config, start
Xray, or serve a proxy.

`PairSupervisor` coordinates two `ManagedChild` direct children, in tests only.
Its caller reports readiness; an optional owned `PairMonitor` can poll the pair
in a background thread to discover direct-child exits and timeouts. The pair
feeds only spawn/exit/cleanup transitions into the existing `Controller` and
never marks entry traffic or `Connected`. It stops the dependent child before
the entry on shutdown and discards output. It does not implement graceful
SIGTERM, descendant termination, parent-crash handling, real-engine health
verification, authenticated readiness, validated core launch, or any real chain. Aether
includes optional helper processes, so direct-child cleanup is insufficient.
Do not use this experimental API to run actual cores or expose a listener.

## Evidence still required

Complete the binary license and provenance review; validate more than a parser
sample; establish real entry traffic; verify process/listener
ownership and the precise chain; test egress with an independently controlled
service; observe DNS and IPv4/IPv6 behavior; kill each core and monitor network
sockets for fallback; repeat cancellation, recovery and shutdown under stress.
Do not expose a serving listener until these gates and process-tree safety exist.

## Narrow runtime evidence

[Run 50650451317](https://github.com/aghorbani84/Veyra/actions/runs/50650451317)
used official Xray v26.11.9 in an isolated loopback-only Linux network
namespace. The Veyra probe completed a request through Xray to fake Aether and
exit SOCKS peers; the fake entry observed the configured exit address and the
fake exit observed the domain and application bytes. A second request did not
succeed after the fake entry stopped. No real Aether, remote exit, DNS, final
egress or packet-level direct-fallback test was involved. See
[testing](../testing/README.md).
