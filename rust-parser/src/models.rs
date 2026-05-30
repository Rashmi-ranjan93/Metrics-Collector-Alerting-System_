use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// A normalized log event emitted to Go aggregator
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEvent {
    pub timestamp: DateTime<Utc>,
    pub source: String,       // filename or "stdin"
    pub level: LogLevel,
    pub method: Option<String>,
    pub path: Option<String>,
    pub status: Option<u16>,
    pub bytes: Option<u64>,
    pub response_ms: Option<f64>,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    pub message: String,      // raw/fallback message
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Info,
    Warn,
    Error,
    Debug,
    Unknown,
}

impl LogLevel {
    pub fn from_status(status: u16) -> Self {
        match status {
            200..=399 => LogLevel::Info,
            400..=499 => LogLevel::Warn,
            500..=599 => LogLevel::Error,
            _ => LogLevel::Unknown,
        }
    }
}

/// Summary statistics after a parse run
#[derive(Debug, Default)]
pub struct ParseSummary {
    pub total_lines: usize,
    pub parsed_ok: usize,
    pub parse_errors: usize,
    pub filtered: usize,
}
