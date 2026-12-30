//! What a host can decide about a run.

use dtl_values::Value;
use std::any::Any;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Settings that a transform cannot change. They can be set on the engine, and
/// for one call to `apply()`.
///
/// `None` means no limit. Going over a limit is an error, so a result is never
/// quietly cut short.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// Stop when a value cannot be used, instead of giving `undefined`.
    pub tetchy: bool,
    /// How deeply transforms may call each other.
    pub depth: usize,
    /// How long everything may take. There is no limit by default, because
    /// large input takes time. Set one if transforms come from people you do
    /// not trust: many small steps can add up to a very long run.
    pub time_limit: Option<Duration>,
    /// How long one regex match may take. Without a limit, PCRE2 still stops
    /// after ten million steps from any one place in the text.
    pub regex_time_limit: Option<Duration>,
    /// The most bytes that one text or bytes value may have. If the input is
    /// larger than this, the size of the input is the limit.
    pub max_value_size: Option<usize>,
    /// The most bytes that the result may have, by [`Value::size`]. Every list
    /// and object that is built on the way has the same limit, except that it
    /// may always be as large as the input.
    pub max_total_size: Option<usize>,
    /// How many bytes to remember of input that stays with the host. When this
    /// is full, what was used least lately is dropped, and read again if needed.
    pub host_cache_size: usize,
    /// How many threads can work at the same time. With more than one, helpers that run a
    /// transform on each item divide long lists. The result is the same.
    ///
    /// This is for the engine as a whole. A thread that calls the engine counts too, so if
    /// enough of those are busy, none are added.
    ///
    /// The helpers and functions of the host are then called on several threads at once.
    pub threads: usize,
    /// How many items a thread does at a time. A list that is not longer is not divided.
    pub batch_size: usize,
}

const MEGABYTE: usize = 1_000_000;

impl Default for Settings {
    fn default() -> Self {
        Settings {
            tetchy: false,
            depth: 50,
            time_limit: None,
            regex_time_limit: Some(Duration::from_millis(100)),
            max_value_size: Some(50 * MEGABYTE),
            max_total_size: Some(250 * MEGABYTE),
            host_cache_size: 16 * MEGABYTE,
            threads: 1,
            batch_size: 1_000,
        }
    }
}

/// What a host provides for one call to `apply()`.
///
/// The functions must be safe to call from several threads at once. That only happens if
/// [`Settings::threads`] is more than 1.
#[derive(Clone, Copy)]
pub struct Options<'a> {
    /// By default these are the engine's.
    pub settings: Option<Settings>,
    /// The time zone for dates that do not say, such as `America/Denver`. By
    /// default this is the engine's.
    pub timezone: Option<&'a str>,
    /// Asked often during the run, which stops when the answer is true. It must
    /// be quick.
    pub stop: &'a (dyn Fn() -> bool + Sync),
    /// Anything of the host's that its helpers need, which
    /// [`Context::host_data`](crate::Context::host_data) gives them.
    pub data: Option<&'a (dyn Any + Sync)>,
    /// Receives the label and value given to `debug()`.
    pub debug: &'a (dyn Fn(&str, &Value) + Sync),
    /// Receives advice about a transform that works, but uses something that will go away.
    /// An engine gives each piece of advice only once.
    pub warn: &'a (dyn Fn(&str) + Sync),
    /// Gives the time, in milliseconds since 1970.
    pub clock: &'a (dyn Fn() -> i64 + Sync),
    /// Fills a buffer with random bytes, good enough for secrets.
    pub random: &'a (dyn Fn(&mut [u8]) + Sync),
}

impl Default for Options<'_> {
    fn default() -> Self {
        Options {
            settings: None,
            timezone: None,
            stop: &|| false,
            data: None,
            debug: &|_, _| {},
            warn: &|_| {},
            clock: &system_time,
            random: &|bytes| getrandom::fill(bytes).expect("the system provides random bytes"),
        }
    }
}

impl From<Settings> for Options<'_> {
    fn from(settings: Settings) -> Self {
        Options { settings: Some(settings), ..Options::default() }
    }
}

fn system_time() -> i64 {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH);
    elapsed.map_or(0, |elapsed| elapsed.as_millis() as i64)
}
