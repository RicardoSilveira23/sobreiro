//! The app's diagnostics log: the file it is appended to, how one entry is written, how often an
//! event may be logged, the texts shown when the app cannot start, and the text Copy diagnostics
//! copies.
pub mod catalogue;
pub mod diagnostics_log;
pub mod diagnostics_message;
pub mod diagnostics_text;
pub mod log_budget;
pub mod log_entry;
pub mod log_quiet;
pub mod placement_log;
