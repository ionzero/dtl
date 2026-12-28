use dtl_syntax::ParseError;
use dtl_values::CoercionError;
use std::fmt;
use std::time::Duration;

/// The only things that stop a transform. Everything else gives a value,
/// which may be `undefined`.
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// An expression is malformed.
    Parse { expression: String, problem: ParseError },
    /// A regex written in an expression is malformed.
    Regex { pattern: String, problem: String },
    /// One regex match took too long. This is never taken for "no match".
    RegexTimeLimit { pattern: String, limit: Duration },
    /// PCRE2 gave up on a match, for example because it needed too much memory.
    RegexFailed { pattern: String, problem: String },
    /// The whole run took too long.
    TimeLimit { limit: Duration },
    /// The host stopped the run.
    Stopped,
    /// The host chose a default time zone that `tz_offset()` does not know.
    UnknownTimezone(String),
    /// A helper that is not registered was called.
    UnknownHelper(String),
    /// A client helper failed. This stops the transform, because the host's own
    /// code went wrong and not the data.
    Helper { name: String, message: String },
    /// The host could not read some of the input.
    Host { message: String },
    /// Transforms called each other too many times without returning, or built
    /// data with too many levels.
    TooDeep { limit: usize },
    /// A range, or a list made to reach a position, would have too many items.
    RangeTooLong { limit: usize },
    /// A value would be larger than one of the settings allows.
    TooLarge { limit: usize, setting: &'static str },
    /// Tetchy mode: a value could not be used where it was given.
    Unusable(CoercionError),
    /// Tetchy mode: a path went through something that is not there.
    MissingPath { path: String },
}

impl From<CoercionError> for Error {
    fn from(error: CoercionError) -> Self {
        Error::Unusable(error)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Parse { expression, problem } => {
                write!(f, "{problem} in: {}", expression.trim())
            }
            Error::Regex { pattern, problem } => write!(f, "invalid regex /{pattern}/: {problem}"),
            Error::RegexTimeLimit { pattern, limit } => {
                write!(f, "/{pattern}/ took longer than {limit:?} on one match")
            }
            Error::RegexFailed { pattern, problem } => {
                write!(f, "/{pattern}/ could not be matched: {problem}")
            }
            Error::Stopped => write!(f, "stopped"),
            Error::TimeLimit { limit } => write!(f, "took longer than {limit:?}"),
            Error::UnknownTimezone(name) => write!(f, "unknown time zone {name:?}"),
            Error::UnknownHelper(name) => write!(f, "unknown helper {name}()"),
            Error::Helper { name, message } => write!(f, "helper {name}() failed: {message}"),
            Error::Host { message } => write!(f, "the input could not be read: {message}"),
            Error::TooDeep { limit } => write!(f, "nested more than {limit} levels deep"),
            Error::RangeTooLong { limit } => write!(f, "a list would have more than {limit} items"),
            Error::TooLarge { limit, setting } => {
                write!(f, "data is larger than {limit} bytes, the limit set by {setting}")
            }
            Error::Unusable(error) => error.fmt(f),
            Error::MissingPath { path } => write!(f, "nothing to read from at {path}"),
        }
    }
}

impl std::error::Error for Error {}
