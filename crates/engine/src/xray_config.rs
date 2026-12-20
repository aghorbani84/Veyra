//! Experimental, TCP-only, unauthenticated SOCKS exit configuration rendering.
//!
//! This is an independent implementation based on Xray v26.11.9 source. One
//! sample passed its config checker; runtime behavior is not verified, it is not
//! safe to deploy, and it is not wired to a launcher.
//! Chain integrity, confidentiality, endpoint ownership, actual DNS and egress
//! are unverified. Never pass its output to a running Xray on the assumption
//! that the configured chain is safe.

use std::net::Ipv4Addr;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConfigError {
    ZeroPort,
    ConflictingLocalPorts,
    DisallowedExit,
}

/// Inputs are deliberately narrow: no arbitrary JSON, outbound options,
/// credentials, hostname lookups, UDP, IPv6 or additional routing rules.
#[derive(Clone, Copy)]
pub struct ExperimentalSocksChain {
    pub app_port: u16,
    pub entry_port: u16,
    pub exit_ip: Ipv4Addr,
    pub exit_port: u16,
}

impl std::fmt::Debug for ExperimentalSocksChain {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("ExperimentalSocksChain([REDACTED])")
    }
}

impl ExperimentalSocksChain {
    /// The address denylist is not a complete IANA special-purpose registry;
    /// acceptance does not prove global reachability or endpoint ownership.
    ///
    /// Render an unverified Xray JSON candidate; it MUST NOT be launched until
    /// Xray's own config checker and independent chain verification pass.
    /// SOCKS without TLS or credentials provides no confidentiality on the leg
    /// after WARP egress, so this is not a production exit policy.
    pub fn render_unverified(self) -> Result<String, ConfigError> {
        if self.app_port == 0 || self.entry_port == 0 || self.exit_port == 0 {
            return Err(ConfigError::ZeroPort);
        }
        if self.app_port == self.entry_port {
            return Err(ConfigError::ConflictingLocalPorts);
        }
        if is_disallowed_exit(self.exit_ip) {
            return Err(ConfigError::DisallowedExit);
        }
        // Only fixed identifiers, fixed literals, numbers and std-formatted IPv4
        // can enter the JSON. No user-provided string is interpolated.
        Ok(format!(
            concat!(
                r#"{{"log":{{"loglevel":"warning"}},"#,
                r#""inbounds":[{{"tag":"app-in","listen":"127.0.0.1","port":{},"#,
                r#""protocol":"socks","settings":{{"auth":"noauth","udp":false}}}}],"#,
                r#""outbounds":[{{"tag":"selected-exit","protocol":"socks","#,
                r#""settings":{{"servers":[{{"address":"{}","port":{}}}]}},"#,
                r#""streamSettings":{{"sockopt":{{"dialerProxy":"aether-entry","#,
                r#""domainStrategy":"AsIs","addressPortStrategy":"none"}}}}}},"#,
                r#"{{"tag":"aether-entry","protocol":"socks","settings":{{"servers":["#,
                r#"{{"address":"127.0.0.1","port":{}}}]}}}}],"#,
                r#""routing":{{"domainStrategy":"AsIs","rules":["#,
                r#"{{"type":"field","inboundTag":["app-in"],"outboundTag":"selected-exit"}}]}}}}"#,
            ),
            self.app_port, self.exit_ip, self.exit_port, self.entry_port
        ))
    }
}

fn is_disallowed_exit(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_broadcast()
        || ip.is_documentation()
        || a == 0
        || a >= 224
        || (a == 100 && (64..=127).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 198 && (b == 18 || b == 19))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> ExperimentalSocksChain {
        ExperimentalSocksChain {
            app_port: 19080,
            entry_port: 19081,
            exit_ip: Ipv4Addr::new(8, 8, 8, 8),
            exit_port: 19082,
        }
    }

    #[test]
    fn config_has_only_loopback_inbound_and_chained_exit() {
        let json = sample().render_unverified().unwrap();
        assert_eq!(
            json,
            concat!(
                r#"{"log":{"loglevel":"warning"},"#,
                r#""inbounds":[{"tag":"app-in","listen":"127.0.0.1","port":19080,"#,
                r#""protocol":"socks","settings":{"auth":"noauth","udp":false}}],"#,
                r#""outbounds":[{"tag":"selected-exit","protocol":"socks","#,
                r#""settings":{"servers":[{"address":"8.8.8.8","port":19082}]},"#,
                r#""streamSettings":{"sockopt":{"dialerProxy":"aether-entry","#,
                r#""domainStrategy":"AsIs","addressPortStrategy":"none"}}},"#,
                r#"{"tag":"aether-entry","protocol":"socks","settings":{"servers":["#,
                r#"{"address":"127.0.0.1","port":19081}]}}],"#,
                r#""routing":{"domainStrategy":"AsIs","rules":["#,
                r#"{"type":"field","inboundTag":["app-in"],"outboundTag":"selected-exit"}]}}"#,
            )
        );
        assert!(!format!("{:?}", sample()).contains("8.8.8.8"));
        assert!(!json.contains("freedom"));
        assert!(!json.contains("\"udp\":true"));
    }

    #[test]
    fn local_ports_must_be_distinct_and_nonzero() {
        for config in [
            ExperimentalSocksChain {
                app_port: 0,
                ..sample()
            },
            ExperimentalSocksChain {
                entry_port: 0,
                ..sample()
            },
            ExperimentalSocksChain {
                exit_port: 0,
                ..sample()
            },
        ] {
            assert_eq!(config.render_unverified(), Err(ConfigError::ZeroPort));
        }
        let mut config = sample();
        config.app_port = config.entry_port;
        assert_eq!(
            config.render_unverified(),
            Err(ConfigError::ConflictingLocalPorts)
        );
    }

    #[test]
    fn refuses_local_private_and_special_exit_addresses() {
        for ip in [
            [0, 1, 2, 3],
            [10, 1, 2, 3],
            [127, 0, 0, 1],
            [169, 254, 0, 1],
            [172, 16, 0, 1],
            [192, 168, 1, 1],
            [100, 64, 0, 1],
            [198, 18, 0, 1],
            [192, 0, 2, 1],
            [224, 0, 0, 1],
            [255, 255, 255, 255],
        ] {
            let config = ExperimentalSocksChain {
                exit_ip: Ipv4Addr::from(ip),
                ..sample()
            };
            assert_eq!(config.render_unverified(), Err(ConfigError::DisallowedExit));
        }
    }
}
