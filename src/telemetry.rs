use ordering_system::LogLevel;
use tracing::Level;

pub(crate) fn init(level: LogLevel) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let level = match level {
        LogLevel::Trace => Level::TRACE,
        LogLevel::Debug => Level::DEBUG,
        LogLevel::Info => Level::INFO,
        LogLevel::Warn => Level::WARN,
        LogLevel::Error => Level::ERROR,
    };

    tracing_subscriber::fmt().with_max_level(level).try_init()
}
