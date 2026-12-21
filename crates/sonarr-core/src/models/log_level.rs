//! Severity levels accepted by Sonarr's log-entry filter.

use serde::{Deserialize, Serialize};

/// A minimum severity for log entries; Sonarr returns entries at this level and above.
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    /// Trace entries and above.
    Trace,
    /// Debug entries and above.
    Debug,
    /// Informational entries and above.
    Info,
    /// Warning entries and above.
    Warn,
    /// Error entries and above.
    Error,
    /// Fatal entries.
    Fatal,
}

impl LogLevel {
    /// Returns the lowercase value accepted by Sonarr's `level` query parameter.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Trace => "trace",
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
            Self::Fatal => "fatal",
        }
    }
}

impl std::fmt::Display for LogLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::LogLevel;

    #[test]
    fn levels_use_lowercase_wire_values() {
        for (level, expected) in [
            (LogLevel::Trace, "trace"),
            (LogLevel::Debug, "debug"),
            (LogLevel::Info, "info"),
            (LogLevel::Warn, "warn"),
            (LogLevel::Error, "error"),
            (LogLevel::Fatal, "fatal"),
        ] {
            assert_eq!(level.as_str(), expected);
            assert_eq!(level.to_string(), expected);
            assert_eq!(
                serde_json::to_string(&level).unwrap(),
                format!("\"{expected}\"")
            );
            assert_eq!(
                serde_json::from_str::<LogLevel>(&format!("\"{expected}\"")).unwrap(),
                level
            );
        }
    }
}
