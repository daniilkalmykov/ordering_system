#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
    MissingVariable(&'static str),
    NonUnicodeVariable(&'static str),
    EmptyDatabaseUrl,
    InvalidServerAddress,
    InvalidMaxConnections,
    InvalidAcquireTimeout,
    InvalidLogLevel,
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::MissingVariable(var) => write!(f, "Missing variable - {}", var),
            ConfigError::NonUnicodeVariable(var) => write!(f, "Not unicode variable - {}", var),
            ConfigError::EmptyDatabaseUrl => write!(f, "Empty database url"),
            ConfigError::InvalidServerAddress => write!(f, "Invalid server address"),
            ConfigError::InvalidMaxConnections => write!(f, "Invalid max connections"),
            ConfigError::InvalidAcquireTimeout => write!(f, "Invalid acquire timeout"),
            ConfigError::InvalidLogLevel => write!(f, "Invalid log level"),
        }
    }
}

impl std::error::Error for ConfigError {}
