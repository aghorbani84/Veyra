# Xray configuration validation — parser only

## Result

**PASS for a single generated sample**, on a GitHub-hosted Linux x86_64 runner:
[official engine research run 50648048963](https://github.com/aghorbani84/Veyra/actions/runs/50648048963),
source revision `5a6d61d`. The release executable identified itself as
`Xray 26.11.9 ... 676eaf6 (go1.27.3 linux/amd64)` and was extracted from the
official release archive after its SHA-256 matched both the GitHub release API
digest and upstream's `.dgst` file. No independent signature was verified.
The command was exactly:

```text
xray run -test -c <restricted-temporary-config.json>
```

The test generated JSON through `ExperimentalSocksChain::render_unverified`,
created each config with `create_new` and mode `0600`, invoked Xray using an
argument array with an empty inherited environment, bounded execution to ten
seconds, drained each output stream while retaining at most 8 KiB, and removed
the temporary files on ordinary completion. The generated sample was **accepted**;
malformed JSON and a syntactically valid configuration with an invalid protocol
were **rejected**. The test does not launch an Xray server or deliberately send
an application request; network activity was not independently monitored.

The checked executable SHA-256 is
`e87bce586acdb9136aa5b1f1d9c8db9f1ea1d145b6d86368c7f6f662f9f6a66d`.
The release archive SHA-256 is
`b651f7e1d9966ee2c1b1ee1bf8b52c72771824d3065dce96bbc8bcc19ed95f82`.
Executable identity is identified by its measured hash, which derives its trust
from the archive's release checksum; this is not an upstream digital signature.

## Shape and scope

The sample includes a `127.0.0.1` no-auth SOCKS inbound (`udp: false`); a named
SOCKS `selected-exit` whose server is a numeric IPv4; an outbound sockopt
`dialerProxy: "aether-entry"`; and an `aether-entry` SOCKS outbound directed to
`127.0.0.1:<entry-port>`. A routing rule selects the exit for the inbound. No
`freedom` direct outbound is present. No Aether process was run, so that port
was **not** verified to belong to Aether. Parser acceptance is not a runtime
route or fail-closed proof; hidden or implicit behavior requires real traffic
and failure tests. The sample contains no credentials and its public IP is a
syntax-only placeholder, not a contacted service.

In the tagged Xray source,
[`transport_sockopt.go`](https://github.com/XTLS/Xray-core/blob/676eaf66f8f05d4d558ee7a74b4736623d3feeb9/infra/conf/transport_sockopt.go)
accepts `AsIs` and `none`; the corresponding
[`dialer.go`](https://github.com/XTLS/Xray-core/blob/676eaf66f8f05d4d558ee7a74b4736623d3feeb9/transport/internet/dialer.go)
can perform domain or SRV/TXT lookups before its `dialerProxy` branch when other
strategies are configured. These settings limit that risk for this sample but
do not prove DNS safety for an application, Aether bootstrap or the exit.
IPv6 exit addresses and UDP are not supported by this renderer. An
unauthenticated SOCKS exit without TLS is not a production security design.

## Reproduction and non-results

The separate `.github/workflows/official-engine-config.yml` can run on a
GitHub-hosted runner without private infrastructure and does not publish or
retain engine binaries. The ignored local test can be explicitly run with
`VEYRA_XRAY_BIN=/absolute/path/to/verified/xray cargo test -p veyra-engine
--test xray_official_config -- --ignored --nocapture`; the test refuses a binary
whose SHA-256 differs from the recorded executable. It requires
`/usr/bin/sha256sum` and assumes a trusted, non-racing executable path; it is
not a production artifact-verification or secure-execution mechanism. Missing
prerequisites fail with `BLOCKED`, not pass. Normal CI leaves the test ignored.

Aether configuration, an actual Aether listener, live chaining, final egress,
independent DNS/IPv6 observation and kill/recovery are **NOT RUN**. A complete
opt-in controlled real-chain test has not been implemented.

## Subsequent isolated traffic test

[Run 50650451317](https://github.com/aghorbani84/Veyra/actions/runs/50650451317)
also executed the official Xray binary with this renderer in a loopback-only
network namespace, with fake entry and exit SOCKS peers. A controlled application
exchange succeeded and failed after the fake entry closed. This exercises Xray's
actual SOCKS chaining but does not start Aether or establish external egress.
