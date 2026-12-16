//! A tiny logger: `LOG_LEVEL` = error | warn | info (default) | debug.
//! stderr only, no dependencies.

use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Error = 0,
    Warn = 1,
    Info = 2,
    Debug = 3,
}

fn threshold() -> Level {
    static T: OnceLock<Level> = OnceLock::new();
    *T.get_or_init(|| {
        match std::env::var("LOG_LEVEL")
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "error" => Level::Error,
            "warn" => Level::Warn,
            "debug" => Level::Debug,
            _ => Level::Info,
        }
    })
}

pub fn log(level: Level, msg: &str) {
    if level <= threshold() {
        let tag = match level {
            Level::Error => "error",
            Level::Warn => "warn",
            Level::Info => "info",
            Level::Debug => "debug",
        };
        eprintln!("[{tag}] {msg}");
    }
}

macro_rules! info {
    ($($a:tt)*) => { $crate::log::log($crate::log::Level::Info, &format!($($a)*)) };
}
macro_rules! warn_ {
    ($($a:tt)*) => { $crate::log::log($crate::log::Level::Warn, &format!($($a)*)) };
}
pub(crate) use {info, warn_};
