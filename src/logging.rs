//! Log levels. Release builds, as deployed, show warnings and errors only; debug
//! builds show everything. `SPLITSECPC_LOG` (`error`, `warn`, `info` or
//! `debug`) overrides either.
//!
//! Errors are failures. Warnings are whatever we do not fully understand (an
//! unknown call, message or packet) and packets or clients turned away; they
//! carry the address or data needed to look into it. `info` follows players
//! around, and `debug` adds every packet.

use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Error,
    Warn,
    Info,
    Debug,
}

impl Level {
    fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "error" => Some(Level::Error),
            "warn" | "warning" => Some(Level::Warn),
            "info" => Some(Level::Info),
            "debug" => Some(Level::Debug),
            _ => None,
        }
    }
}

fn chosen(setting: Option<&str>, debug_build: bool) -> Level {
    setting.and_then(Level::parse).unwrap_or(if debug_build {
        Level::Debug
    } else {
        Level::Warn
    })
}

pub fn enabled(level: Level) -> bool {
    static CHOSEN: OnceLock<Level> = OnceLock::new();
    level
        <= *CHOSEN.get_or_init(|| {
            let setting = std::env::var("SPLITSECPC_LOG").ok();
            chosen(setting.as_deref(), cfg!(debug_assertions))
        })
}

/// Errors and warnings go to standard error, the rest to standard output. The
/// message is only formatted if it is shown.
macro_rules! log_error {
    ($($message:tt)*) => {
        if $crate::logging::enabled($crate::logging::Level::Error) {
            eprintln!($($message)*)
        }
    };
}
macro_rules! log_warn {
    ($($message:tt)*) => {
        if $crate::logging::enabled($crate::logging::Level::Warn) {
            eprintln!($($message)*)
        }
    };
}
macro_rules! log_info {
    ($($message:tt)*) => {
        if $crate::logging::enabled($crate::logging::Level::Info) {
            println!($($message)*)
        }
    };
}
macro_rules! log_debug {
    ($($message:tt)*) => {
        if $crate::logging::enabled($crate::logging::Level::Debug) {
            println!($($message)*)
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn releases_are_quiet_unless_asked() {
        assert_eq!(chosen(None, false), Level::Warn);
        assert_eq!(chosen(None, true), Level::Debug);
        assert_eq!(chosen(Some("DEBUG"), false), Level::Debug);
        assert_eq!(chosen(Some("error"), true), Level::Error);
        assert_eq!(chosen(Some("nonsense"), false), Level::Warn);
    }
}
