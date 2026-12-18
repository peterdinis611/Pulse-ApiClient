//! Lightweight structured logging for the Pulse stack.
//!
//! ```ignore
//! pulse_log::init_from_env();
//! pulse_log::info!("pulse.run", "collection started"; "name" => "pets", "requests" => 3);
//! ```
//!
//! Env: `PULSE_LOG=info|debug|trace|warn|error|off` (falls back to `RUST_LOG`).

mod level;
mod logger;
mod record;
mod sink;

pub use level::{parse_level_filter, Level};
pub use logger::{
    clear_recent, current_level, init, init_from_env, log, log_message, log_with_fields, recent,
    recent_json, set_level, set_sink,
};
pub use record::Record;
pub use sink::{Format, MemorySink, MultiSink, Sink, StderrSink, StdoutSink};

#[macro_export]
macro_rules! log_at {
    ($level:expr, $target:expr, $msg:expr $(,)? ) => {{
        $crate::log($crate::Record::new($level, $target, $msg));
    }};
    ($level:expr, $target:expr, $msg:expr ; $($key:expr => $value:expr),+ $(,)? ) => {{
        let mut fields = ::serde_json::Map::new();
        $(
            fields.insert(::std::string::String::from($key), ::serde_json::json!($value));
        )+
        $crate::log($crate::Record::new($level, $target, $msg).with_fields(fields));
    }};
}

#[macro_export]
macro_rules! trace {
    ($target:expr, $($args:tt)*) => {
        $crate::log_at!($crate::Level::Trace, $target, $($args)*)
    };
}

#[macro_export]
macro_rules! debug {
    ($target:expr, $($args:tt)*) => {
        $crate::log_at!($crate::Level::Debug, $target, $($args)*)
    };
}

#[macro_export]
macro_rules! info {
    ($target:expr, $($args:tt)*) => {
        $crate::log_at!($crate::Level::Info, $target, $($args)*)
    };
}

#[macro_export]
macro_rules! warn {
    ($target:expr, $($args:tt)*) => {
        $crate::log_at!($crate::Level::Warn, $target, $($args)*)
    };
}

#[macro_export]
macro_rules! error {
    ($target:expr, $($args:tt)*) => {
        $crate::log_at!($crate::Level::Error, $target, $($args)*)
    };
}
