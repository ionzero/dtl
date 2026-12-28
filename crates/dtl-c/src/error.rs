//! Reporting errors.

use crate::{give, take};
use dtl::Error;

/// The numbers of `dtl_error_code` in the header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Code {
    Argument = 1,
    Internal = 2,
    Json = 3,
    Parse = 10,
    Regex = 11,
    UnknownHelper = 12,
    Helper = 13,
    Timezone = 14,
    Host = 15,
    TimeLimit = 20,
    RegexTimeLimit = 21,
    RegexFailed = 22,
    TooDeep = 23,
    TooLarge = 24,
    Stopped = 25,
    Tetchy = 30,
}

/// A `dtl_error`.
pub struct Failure {
    code: Code,
    message: String,
}

impl Failure {
    pub(crate) fn new(code: Code, message: impl ToString) -> Self {
        Failure { code, message: message.to_string() }
    }
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        let code = match &error {
            Error::Parse { .. } => Code::Parse,
            Error::Regex { .. } => Code::Regex,
            Error::UnknownHelper(_) => Code::UnknownHelper,
            Error::Helper { .. } => Code::Helper,
            Error::UnknownTimezone(_) => Code::Timezone,
            Error::Host { .. } => Code::Host,
            Error::Stopped => Code::Stopped,
            Error::TimeLimit { .. } => Code::TimeLimit,
            Error::RegexTimeLimit { .. } => Code::RegexTimeLimit,
            Error::RegexFailed { .. } => Code::RegexFailed,
            Error::TooDeep { .. } => Code::TooDeep,
            Error::TooLarge { .. } | Error::RangeTooLong { .. } => Code::TooLarge,
            Error::Unusable(_) | Error::MissingPath { .. } => Code::Tetchy,
        };
        Failure::new(code, error)
    }
}

/// Reports a failure if C asked for it, and gives the NULL to return.
pub(crate) unsafe fn fail<T>(error: *mut *mut Failure, failure: Failure) -> *mut T {
    if !error.is_null() {
        error.write(give(failure));
    }
    std::ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn dtl_error_get_code(error: *const Failure) -> i32 {
    error.as_ref().map_or(0, |error| error.code as i32)
}

#[no_mangle]
pub unsafe extern "C" fn dtl_error_message(error: *const Failure, length: *mut usize) -> *const u8 {
    let message = error.as_ref().map_or("", |error| &error.message);
    if !length.is_null() {
        length.write(message.len());
    }
    message.as_ptr()
}

#[no_mangle]
pub unsafe extern "C" fn dtl_error_free(error: *mut Failure) {
    drop(take(error));
}
