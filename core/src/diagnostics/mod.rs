//! The app's diagnostics log: the file it is appended to, how one entry is written, how often an
//! event may be logged, and the texts shown when the app cannot start.
pub mod catalogue;
pub mod diagnostics_log;
pub mod diagnostics_message;
pub mod log_budget;
pub mod log_entry;
pub mod log_quiet;
pub mod placement_log;
