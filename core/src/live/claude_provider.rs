//! Claude Code's usage as a provider: one poll for it, and the keeping of its reading in
//! `usage.json`, where the pill, the flyout and the alerts read it.
//!
//! Nothing it hands to the log or the trace holds a token or the words of an error.
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use chrono::{DateTime, Utc};

use super::live_poll::{self, LivePollResult, PollOutcome};
use super::live_schedule::LiveSchedule;
use super::live_usage_client::{Cancelled, LiveUsageClient};
use super::usage_api_json::ModelLimit;
use crate::diagnostics::catalogue::{self, ErrorCode};
use crate::diagnostics::log_quiet::LogQuiet;
use crate::limits::{Limit, limit_list, providers};
use crate::polling::{Keep, Provider, ProviderPoll, Trace};
use crate::usage::usage_file::{self, ForMerge};
use crate::usage::usage_merge::{self, ReadingFrom};
use crate::usage::{RateLimits, UsageSnapshot};

/// How long to wait before a second try at a `usage.json` that the bridge holds.
const STORE_RETRY_DELAY: Duration = Duration::from_millis(50);

/// What makes one poll: it is handed the schedule, the time, and the flag that gives the
/// poll up.
type Poll = Box<
    dyn Fn(&LiveSchedule, DateTime<Utc>, &AtomicBool) -> Result<LivePollResult, Cancelled>
        + Send
        + Sync,
>;

/// Claude Code's usage, as the poller sees it.
pub struct ClaudeProvider {
    poll: Poll,
    usage_path: PathBuf,
    trace: Option<Trace>,
    /// The last `usage.json` that could be read, shown again while the file cannot be.
    ///
    /// A `Mutex` lets one thread at a time at what is inside. The provider is shared between
    /// the thread that gathers what is drawn and others, and Rust lets a shared value be
    /// changed only through something like this. Only [`Provider::limits`] changes it.
    last: Mutex<Option<UsageSnapshot>>,
    /// The models' weekly limits of the last answer that brought a reading, and when it was
    /// taken in. They are in no file.
    models: Arc<Mutex<Models>>,
    /// What the last keep came to, so that a failure that repeats poll after poll is written
    /// once, and written again after a keep that succeeded.
    stored: Arc<Mutex<LogQuiet<Stored>>>,
    /// True once no reading is to be saved any more. Held while one is saved.
    stopped: Arc<Mutex<bool>>,
}

impl ClaudeProvider {
    /// The provider the app uses: each poll reads the sign-in file at `credentials_path` and
    /// asks through `client`. Readings are kept in the `usage.json` at `usage_path`. `trace`
    /// is told, in a line, when a reading could not be saved.
    pub fn new(
        client: LiveUsageClient,
        credentials_path: &Path,
        usage_path: &Path,
        trace: Option<Trace>,
    ) -> ClaudeProvider {
        let credentials_path = credentials_path.to_path_buf();
        ClaudeProvider::with_poll(
            move |schedule, now, cancelled| {
                live_poll::run(&credentials_path, &client, schedule, now, cancelled)
            },
            usage_path,
            trace,
        )
    }

    /// A provider whose poll is `poll`. The tests hand in polls that read no sign-in and ask
    /// nobody.
    pub fn with_poll(
        poll: impl Fn(&LiveSchedule, DateTime<Utc>, &AtomicBool) -> Result<LivePollResult, Cancelled>
        + Send
        + Sync
        + 'static,
        usage_path: &Path,
        trace: Option<Trace>,
    ) -> ClaudeProvider {
        ClaudeProvider {
            poll: Box::new(poll),
            usage_path: usage_path.to_path_buf(),
            trace,
            last: Mutex::new(None),
            models: Arc::default(),
            stored: Arc::new(Mutex::new(LogQuiet::new())),
            stopped: Arc::default(),
        }
    }

    /// Ends the saving of readings, for good: a save under way is waited for, and a poll that
    /// answers later writes nothing. For the removal of Sobreiro's files.
    pub fn stop_saving(&self) {
        *self
            .stopped
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = true;
    }

    /// Whether `usage.json` holds something else than the limits were last made from, or cannot be
    /// read now. After a poll's own save was drawn it does not.
    pub fn is_news(&self) -> bool {
        let read = usage_file::read(&self.usage_path);
        read.is_none() || read != *self.last()
    }

    /// A lock is "poisoned" when a thread stopped with an error while it held it. What is inside
    /// is still a whole snapshot or none, so it is used all the same.
    fn last(&self) -> MutexGuard<'_, Option<UsageSnapshot>> {
        match self.last.lock() {
            Ok(last) => last,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

impl Provider for ClaudeProvider {
    fn name(&self) -> &str {
        providers::CLAUDE
    }

    fn poll(
        &self,
        schedule: &LiveSchedule,
        now: DateTime<Utc>,
        cancelled: &AtomicBool,
    ) -> Result<ProviderPoll, Cancelled> {
        let result = (self.poll)(schedule, now, cancelled)?;
        // With no sign-in left, the models of the one that was there go. The file can outlive it:
        // Claude Code keeps other sign-ins in it too.
        if matches!(
            result.outcome,
            PollOutcome::Missing | PollOutcome::Unreadable
        ) {
            *locked(&self.models) = Models::default();
        }
        let (models, kept_models) = (result.models, self.models.clone());
        // A poll that brought a reading gives the caller a way to keep it. The reading, the
        // path and the trace move into that function, which is all it needs.
        let keep = result.limits.map(|limits| -> Keep {
            let usage_path = self.usage_path.clone();
            let trace = self.trace.clone();
            let quiet = self.stored.clone();
            let stopped = self.stopped.clone();
            Box::new(move |at| {
                let stopped = stopped
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if *stopped {
                    return;
                }
                *locked(&kept_models) = Models {
                    limits: models,
                    observed_at: Some(at),
                };
                let stored = store(&usage_path, &limits, at);
                let mut quiet = match quiet.lock() {
                    Ok(quiet) => quiet,
                    Err(poisoned) => poisoned.into_inner(),
                };
                if !quiet.changed(stored) {
                    return;
                }
                if let (Some(trace), Some((code, line))) = (trace.as_ref(), stored.line()) {
                    trace(Some(code), &line);
                }
            })
        });
        Ok(ProviderPoll {
            schedule: result.schedule,
            state: result.state,
            log: format!("Live usage {}", result.outcome.name()),
            keep,
        })
    }

    fn limits(&self, now: DateTime<Utc>) -> Vec<Limit> {
        let mut last = self.last();
        if let Some(read) = usage_file::read(&self.usage_path) {
            *last = Some(read);
        }
        let mut list = limit_list::from(last.as_ref(), now);
        let models = locked(&self.models);
        if let Some(observed_at) = models.observed_at
            && last.is_some()
        {
            limit_list::add_models(&mut list, &models.limits, observed_at, now);
        }
        list
    }
}

/// What is held of the models' limits.
#[derive(Default)]
struct Models {
    limits: Vec<ModelLimit>,
    observed_at: Option<DateTime<Utc>>,
}

fn locked(models: &Mutex<Models>) -> MutexGuard<'_, Models> {
    match models.lock() {
        Ok(models) => models,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// Merges a reading into `usage.json`, the way the bridge does, so the pill, the flyout and
/// the alerts read one state. A Live usage reading comes from Anthropic itself: within a
/// period it replaces the stored session and weekly windows whatever their percentage.
///
/// A `usage.json` the bridge holds is tried once more, fifty milliseconds later: the one
/// place where a provider waits, on the thread that keeps the reading. Still held, this
/// reading is skipped and not written over what the file keeps, the spend among it.
fn store(usage_path: &Path, limits: &RateLimits, now: DateTime<Utc>) -> Stored {
    let stored = match usage_file::read_for_merge(usage_path) {
        ForMerge::SafeToWrite(stored) => stored,
        ForMerge::NotNow => {
            std::thread::sleep(STORE_RETRY_DELAY);
            match usage_file::read_for_merge(usage_path) {
                ForMerge::SafeToWrite(stored) => stored,
                ForMerge::NotNow => {
                    return Stored::Busy;
                }
            }
        }
    };
    let merged = usage_merge::merge(stored.as_ref(), limits, now, ReadingFrom::LiveUsage);
    match usage_file::write(usage_path, &merged) {
        Ok(()) => Stored::Saved,
        Err(error) => Stored::NotWritten(error.kind()),
    }
}

/// What a keep came to. Its key in the log is the outcome, not the words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stored {
    Saved,
    /// `usage.json` was held by another writer.
    Busy,
    /// The file could not be written; the kind of the failure.
    NotWritten(std::io::ErrorKind),
}

impl Stored {
    /// The line for a failed keep. The kind of the failure and not its words, which can name a
    /// folder of this PC.
    fn line(self) -> Option<(&'static ErrorCode, String)> {
        match self {
            Stored::Saved => None,
            Stored::Busy => Some((
                &catalogue::F106,
                "usage.json was busy, so this Live usage reading was not saved".to_string(),
            )),
            Stored::NotWritten(kind) => Some((
                &catalogue::F107,
                format!("saving the Live usage reading failed: {kind:?}"),
            )),
        }
    }
}
