//! Narrow, non-secret experimental SOCKS-exit profile import.
//!
//! This is not an Xray JSON importer, credential store, secure persistence
//! facility, endpoint verification, or authorization to start a core. The format
//! intentionally cannot represent credentials or arbitrary Xray configuration.

use crate::xray_config::{ConfigError, ExperimentalSocksChain};
use std::net::Ipv4Addr;

/// A limit on the complete UTF-8 input, before parsing or allocation.
pub const MAX_PROFILE_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProfileError {
    TooLarge,
    InvalidEncoding,
    InvalidSyntax,
    UnknownField,
    DuplicateField,
    MissingField,
    UnsupportedVersion,
    InvalidValue,
    InvalidChain(ConfigError),
}

/// Values contain no credentials. A parsed profile is only syntactically valid.
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct Profile {
    pub app_port: u16,
    pub entry_port: u16,
    pub exit_ip: Ipv4Addr,
    pub exit_port: u16,
}

impl std::fmt::Debug for Profile {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Profile([REDACTED])")
    }
}

impl Profile {
    /// Parse a bounded, strict `key=value` document. Unknown fields, duplicate
    /// fields, extra separators, unsupported versions and nonnumeric ports fail
    /// closed. Errors never include input values or paths.
    pub fn parse(bytes: &[u8]) -> Result<Self, ProfileError> {
        if bytes.len() > MAX_PROFILE_BYTES {
            return Err(ProfileError::TooLarge);
        }
        let text = std::str::from_utf8(bytes).map_err(|_| ProfileError::InvalidEncoding)?;
        let mut version = None;
        let mut app_port = None;
        let mut entry_port = None;
        let mut exit_ip = None;
        let mut exit_port = None;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let (key, value) = line.split_once('=').ok_or(ProfileError::InvalidSyntax)?;
            let (key, value) = (key.trim(), value.trim());
            if value.is_empty() || value.contains('=') {
                return Err(ProfileError::InvalidSyntax);
            }
            match key {
                "version" => insert(&mut version, value)?,
                "app_port" => insert(&mut app_port, value)?,
                "entry_port" => insert(&mut entry_port, value)?,
                "exit_ipv4" => insert(&mut exit_ip, value)?,
                "exit_port" => insert(&mut exit_port, value)?,
                _ => return Err(ProfileError::UnknownField),
            }
        }
        if version.ok_or(ProfileError::MissingField)? != "1" {
            return Err(ProfileError::UnsupportedVersion);
        }
        let profile = Self {
            app_port: port(app_port)?,
            entry_port: port(entry_port)?,
            exit_ip: exit_ip
                .ok_or(ProfileError::MissingField)?
                .parse()
                .map_err(|_| ProfileError::InvalidValue)?,
            exit_port: port(exit_port)?,
        };
        // Use the same address and port restrictions as the renderer. This is
        // not proof that the address is globally reachable or belongs to an exit.
        profile
            .chain()
            .render_unverified()
            .map_err(ProfileError::InvalidChain)?;
        Ok(profile)
    }

    pub fn chain(self) -> ExperimentalSocksChain {
        ExperimentalSocksChain {
            app_port: self.app_port,
            entry_port: self.entry_port,
            exit_ip: self.exit_ip,
            exit_port: self.exit_port,
        }
    }

    /// Canonical export contains only the four numeric fields. Exit addresses
    /// and port metadata may be sensitive; callers must protect the output.
    pub fn export(self) -> String {
        format!(
            "version=1\napp_port={}\nentry_port={}\nexit_ipv4={}\nexit_port={}\n",
            self.app_port, self.entry_port, self.exit_ip, self.exit_port
        )
    }
}

fn insert<'a>(slot: &mut Option<&'a str>, value: &'a str) -> Result<(), ProfileError> {
    if slot.replace(value).is_some() {
        return Err(ProfileError::DuplicateField);
    }
    Ok(())
}

fn port(value: Option<&str>) -> Result<u16, ProfileError> {
    let value = value.ok_or(ProfileError::MissingField)?;
    if value.len() > 5 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(ProfileError::InvalidValue);
    }
    value.parse().map_err(|_| ProfileError::InvalidValue)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str =
        "version=1\napp_port=19080\nentry_port=19081\nexit_ipv4=8.8.8.8\nexit_port=19082\n";

    #[test]
    fn round_trip_does_not_verify_or_start_a_chain() {
        let profile = Profile::parse(VALID.as_bytes()).unwrap();
        assert_eq!(Profile::parse(profile.export().as_bytes()), Ok(profile));
        let debug = format!("{profile:?}");
        assert!(!debug.contains("8.8.8.8"));
        assert!(!debug.contains("19080"));
        assert!(profile
            .chain()
            .render_unverified()
            .unwrap()
            .contains("aether-entry"));
    }

    #[test]
    fn refuses_secrets_unknown_duplicate_and_unsupported_fields() {
        assert_eq!(
            Profile::parse(format!("{VALID}password=secret\n").as_bytes()),
            Err(ProfileError::UnknownField)
        );
        assert_eq!(
            Profile::parse(format!("{VALID}version=1\n").as_bytes()),
            Err(ProfileError::DuplicateField)
        );
        assert_eq!(
            Profile::parse(VALID.replace("version=1", "version=2").as_bytes()),
            Err(ProfileError::UnsupportedVersion)
        );
        assert_eq!(
            Profile::parse(VALID.replace("exit_port=19082", "").as_bytes()),
            Err(ProfileError::MissingField)
        );
        assert_eq!(
            Profile::parse(VALID.replace("exit_port=19082", "exit_port=1=2").as_bytes()),
            Err(ProfileError::InvalidSyntax)
        );
    }

    #[test]
    fn enforces_size_encoding_and_chain_constraints() {
        assert_eq!(
            Profile::parse(&vec![b'x'; MAX_PROFILE_BYTES + 1]),
            Err(ProfileError::TooLarge)
        );
        assert_eq!(Profile::parse(&[0xff]), Err(ProfileError::InvalidEncoding));
        assert!(matches!(
            Profile::parse(VALID.replace("8.8.8.8", "127.0.0.1").as_bytes()),
            Err(ProfileError::InvalidChain(ConfigError::DisallowedExit))
        ));
        assert!(matches!(
            Profile::parse(
                VALID
                    .replace("entry_port=19081", "entry_port=19080")
                    .as_bytes()
            ),
            Err(ProfileError::InvalidChain(
                ConfigError::ConflictingLocalPorts
            ))
        ));
        assert_eq!(
            Profile::parse(VALID.replace("exit_port=19082", "exit_port=-1").as_bytes()),
            Err(ProfileError::InvalidValue)
        );
    }
}
