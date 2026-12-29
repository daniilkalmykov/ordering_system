use std::{
    env::VarError,
    net::SocketAddr,
    num::{NonZeroU32, NonZeroU64},
    str::FromStr,
    time::Duration,
};

use crate::ConfigError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl FromStr for LogLevel {
    type Err = ConfigError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            level if level.eq_ignore_ascii_case("trace") => Ok(Self::Trace),
            level if level.eq_ignore_ascii_case("debug") => Ok(Self::Debug),
            level if level.eq_ignore_ascii_case("info") => Ok(Self::Info),
            level if level.eq_ignore_ascii_case("warn") => Ok(Self::Warn),
            level if level.eq_ignore_ascii_case("error") => Ok(Self::Error),
            _ => Err(ConfigError::InvalidLogLevel),
        }
    }
}

pub struct Config {
    database_url: String,
    server_addr: SocketAddr,
    max_connections: u32,
    acquire_timeout: Duration,
    log_level: LogLevel,
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(std::env::var)
    }

    pub fn database_url(&self) -> &str {
        &self.database_url
    }

    pub fn server_addr(&self) -> SocketAddr {
        self.server_addr
    }

    pub fn max_connections(&self) -> u32 {
        self.max_connections
    }

    pub fn acquire_timeout(&self) -> Duration {
        self.acquire_timeout
    }

    pub fn log_level(&self) -> LogLevel {
        self.log_level
    }

    fn from_lookup(
        lookup: impl Fn(&'static str) -> Result<String, VarError>,
    ) -> Result<Self, ConfigError> {
        const DATABASE_URL: &str = "DATABASE_URL";
        const SERVER_ADDR: &str = "SERVER_ADDR";
        const MAX_CONNECTIONS: &str = "DB_MAX_CONNECTIONS";
        const ACQUIRE_TIMEOUT: &str = "DB_ACQUIRE_TIMEOUT_SECS";
        const LOG_LEVEL: &str = "LOG_LEVEL";
        const MAX_ACQUIRE_TIMEOUT_SECS: u64 = 3600;

        let env_or_default = |name: &'static str, default: Option<&str>| match lookup(name) {
            Ok(value) => Ok(value),

            Err(VarError::NotPresent) => default
                .map(str::to_owned)
                .ok_or(ConfigError::MissingVariable(name)),

            Err(VarError::NotUnicode(_)) => Err(ConfigError::NonUnicodeVariable(name)),
        };

        let database_url = env_or_default(DATABASE_URL, None)?;

        if database_url.trim().is_empty() {
            return Err(ConfigError::EmptyDatabaseUrl);
        }

        let server_addr = env_or_default(SERVER_ADDR, Some("127.0.0.1:3000"))?
            .parse::<SocketAddr>()
            .map_err(|_| ConfigError::InvalidServerAddress)?;

        let max_connections = env_or_default(MAX_CONNECTIONS, Some("10"))?
            .parse::<NonZeroU32>()
            .map_err(|_| ConfigError::InvalidMaxConnections)?
            .get();

        let secs = env_or_default(ACQUIRE_TIMEOUT, Some("5"))?
            .parse::<NonZeroU64>()
            .map_err(|_| ConfigError::InvalidAcquireTimeout)?
            .get();

        if secs > MAX_ACQUIRE_TIMEOUT_SECS {
            return Err(ConfigError::InvalidAcquireTimeout);
        }

        let acquire_timeout = Duration::from_secs(secs);
        let log_level = env_or_default(LOG_LEVEL, Some("INFO"))?.parse::<LogLevel>()?;

        Ok(Self {
            database_url,
            server_addr,
            max_connections,
            acquire_timeout,
            log_level,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "postgres://localhost/test_db";

    fn with_variable(key: &str, value: &str) -> Result<Config, ConfigError> {
        Config::from_lookup(|name| match name {
            _ if name == key => Ok(value.to_owned()),
            "DATABASE_URL" => Ok(URL.to_owned()),
            _ => Err(VarError::NotPresent),
        })
    }

    #[test]
    fn uses_default_values() {
        let config = with_variable("DATABASE_URL", URL).unwrap();

        assert_eq!(config.database_url(), URL);
        assert_eq!(
            config.server_addr(),
            SocketAddr::from(([127, 0, 0, 1], 3000))
        );
        assert_eq!(config.max_connections(), 10);
        assert_eq!(config.acquire_timeout(), Duration::from_secs(5));
        assert_eq!(config.log_level(), LogLevel::Info);
    }

    #[test]
    fn uses_custom_values() {
        let url = "postgres://localhost/custom_db";
        let config = Config::from_lookup(|name| match name {
            "DATABASE_URL" => Ok(url.to_owned()),
            "SERVER_ADDR" => Ok("0.0.0.0:8080".to_owned()),
            "DB_MAX_CONNECTIONS" => Ok("42".to_owned()),
            "DB_ACQUIRE_TIMEOUT_SECS" => Ok("17".to_owned()),
            "LOG_LEVEL" => Ok("DEBUG".to_owned()),
            _ => Err(VarError::NotPresent),
        })
        .unwrap();

        assert_eq!(config.database_url(), url);
        assert_eq!(config.server_addr(), SocketAddr::from(([0, 0, 0, 0], 8080)));
        assert_eq!(config.max_connections(), 42);
        assert_eq!(config.acquire_timeout(), Duration::from_secs(17));
        assert_eq!(config.log_level(), LogLevel::Debug);
    }

    #[test]
    fn rejects_missing_database_url() {
        let result = Config::from_lookup(|_| Err(VarError::NotPresent));
        assert_eq!(
            result.err(),
            Some(ConfigError::MissingVariable("DATABASE_URL"))
        );
    }

    #[test]
    fn rejects_blank_database_url() {
        for url in ["", "    ", "\t \n", "\u{2002}"] {
            let result = with_variable("DATABASE_URL", url);
            assert_eq!(result.err(), Some(ConfigError::EmptyDatabaseUrl), "{url:?}");
        }
    }

    #[test]
    fn rejects_non_unicode_variables() {
        for key in [
            "DATABASE_URL",
            "SERVER_ADDR",
            "DB_MAX_CONNECTIONS",
            "DB_ACQUIRE_TIMEOUT_SECS",
            "LOG_LEVEL",
        ] {
            let result = Config::from_lookup(|name| match name {
                _ if name == key => Err(VarError::NotUnicode(Default::default())),
                "DATABASE_URL" => Ok(URL.to_owned()),
                _ => Err(VarError::NotPresent),
            });
            assert_eq!(
                result.err(),
                Some(ConfigError::NonUnicodeVariable(key)),
                "{key}"
            );
        }
    }

    #[test]
    fn accepts_valid_server_addresses() {
        for (value, expected) in [
            ("127.0.0.1:4321", SocketAddr::from(([127, 0, 0, 1], 4321))),
            (
                "[::1]:3000",
                SocketAddr::from((std::net::Ipv6Addr::LOCALHOST, 3000)),
            ),
            ("0.0.0.0:3456", SocketAddr::from(([0, 0, 0, 0], 3456))),
        ] {
            let config = with_variable("SERVER_ADDR", value)
                .unwrap_or_else(|err| panic!("{value:?}: {err:?}"));
            assert_eq!(config.server_addr(), expected, "{value:?}");
        }
    }

    #[test]
    fn rejects_invalid_server_addresses() {
        for value in ["", "localhost", "bad", "127.0.0.1:65536"] {
            let result = with_variable("SERVER_ADDR", value);
            assert_eq!(
                result.err(),
                Some(ConfigError::InvalidServerAddress),
                "{value:?}"
            );
        }
    }

    #[test]
    fn accepts_valid_max_connections() {
        for (value, expected) in [("1", 1), ("42", 42), ("4294967295", u32::MAX)] {
            let config = with_variable("DB_MAX_CONNECTIONS", value)
                .unwrap_or_else(|err| panic!("{value:?}: {err:?}"));
            assert_eq!(config.max_connections(), expected, "{value:?}");
        }
    }

    #[test]
    fn rejects_invalid_max_connections() {
        for value in ["0", "-1", "", " ", "abc", "2.5", "4294967296"] {
            let result = with_variable("DB_MAX_CONNECTIONS", value);
            assert_eq!(
                result.err(),
                Some(ConfigError::InvalidMaxConnections),
                "{value:?}"
            );
        }
    }

    #[test]
    fn accepts_valid_acquire_timeout() {
        for (value, expected) in [("1", 1), ("42", 42), ("3599", 3599), ("3600", 3600)] {
            let config = with_variable("DB_ACQUIRE_TIMEOUT_SECS", value)
                .unwrap_or_else(|err| panic!("{value:?}: {err:?}"));
            assert_eq!(
                config.acquire_timeout(),
                Duration::from_secs(expected),
                "{value:?}"
            );
        }
    }

    #[test]
    fn rejects_invalid_acquire_timeout() {
        for value in [
            "0",
            "-1",
            "",
            " ",
            "abc",
            "2.5",
            "3601",
            "18446744073709551615",
            "18446744073709551616",
        ] {
            let result = with_variable("DB_ACQUIRE_TIMEOUT_SECS", value);
            assert_eq!(
                result.err(),
                Some(ConfigError::InvalidAcquireTimeout),
                "{value:?}"
            );
        }
    }

    #[test]
    fn accepts_case_insensitive_log_levels() {
        for (variants, expected) in [
            (["Trace", "TRACE", "trace", "tRACE"], LogLevel::Trace),
            (["Debug", "DEBUG", "debug", "dEBUG"], LogLevel::Debug),
            (["Info", "INFO", "info", "iNFO"], LogLevel::Info),
            (["Warn", "WARN", "warn", "wARN"], LogLevel::Warn),
            (["Error", "ERROR", "error", "eRROR"], LogLevel::Error),
        ] {
            for value in variants {
                let config = with_variable("LOG_LEVEL", value)
                    .unwrap_or_else(|err| panic!("{value:?}: {err:?}"));
                assert_eq!(config.log_level(), expected, "{value:?}");
            }
        }
    }

    #[test]
    fn rejects_invalid_log_levels() {
        for value in ["", "verbose", "none", "SENSITIVE", "WRN"] {
            let result = with_variable("LOG_LEVEL", value);
            assert_eq!(
                result.err(),
                Some(ConfigError::InvalidLogLevel),
                "{value:?}"
            );
        }
    }
}
