//! A safe layer over the PCRE2 library. All of DTL's unsafe code is here.

use pcre2_sys::*;
use std::ffi::c_void;
use std::ptr::{null_mut, NonNull};
use std::time::Instant;

/// Memory for remembering where a match can go back to, in kilobytes.
const MAX_HEAP: u32 = 64 << 10;
/// The clock is read once in this many steps, because reading it is slower than
/// taking one. That is well under a millisecond for nearly every pattern.
const STEPS_PER_CHECK: u32 = 256;
/// What `check_clock` returns to stop a match.
const OUT_OF_TIME: i32 = PCRE2_ERROR_CALLOUT_MAX - 1;
const PCRE2_ERROR_CALLOUT_MAX: i32 = -1000;

// The pcre2-sys crate leaves this function out.
extern "C" {
    fn pcre2_set_callout_8(
        context: *mut pcre2_match_context_8,
        callout: Option<unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32>,
        data: *mut c_void,
    ) -> i32;
}

/// A compiled pattern.
#[derive(Debug)]
pub struct Pattern {
    code: NonNull<pcre2_code_8>,
    /// Capture names and their numbers.
    pub names: Vec<(String, usize)>,
}

// PCRE2 never changes a pattern once it is compiled.
unsafe impl Send for Pattern {}
unsafe impl Sync for Pattern {}

/// Where to start looking, which must be the start of a character.
pub struct Start {
    pub at: usize,
    /// Whether to accept an empty match right there.
    pub may_be_empty: bool,
}

/// Why a search was given up.
pub enum Stop {
    Time,
    Other(String),
}

/// Start and end positions of a match, then of each capture.
pub type Positions = Vec<Option<(usize, usize)>>;

impl Pattern {
    pub fn new(pattern: &str, options: u32) -> Result<Self, String> {
        // \C could match part of a character. The callouts are for the clock.
        let options = options | PCRE2_UTF | PCRE2_NEVER_BACKSLASH_C | PCRE2_AUTO_CALLOUT;
        let (mut error, mut offset) = (0, 0);
        let code = unsafe {
            let start = pattern.as_ptr();
            pcre2_compile_8(start, pattern.len(), options, &mut error, &mut offset, null_mut())
        };
        match NonNull::new(code) {
            Some(code) => Ok(Pattern { code, names: unsafe { read_names(code.as_ptr()) } }),
            None => Err(format!("{} at position {offset}", message(error))),
        }
    }
}

impl Drop for Pattern {
    fn drop(&mut self) {
        unsafe { pcre2_code_free_8(self.code.as_ptr()) }
    }
}

/// The name table is a list of entries of one size: two bytes for the number of
/// the capture, then its name, ending in a zero.
unsafe fn read_names(code: *mut pcre2_code_8) -> Vec<(String, usize)> {
    let (mut count, mut size) = (0_u32, 0_u32);
    let mut table: *const u8 = std::ptr::null();
    pcre2_pattern_info_8(code, PCRE2_INFO_NAMECOUNT, (&mut count as *mut u32).cast());
    pcre2_pattern_info_8(code, PCRE2_INFO_NAMEENTRYSIZE, (&mut size as *mut u32).cast());
    pcre2_pattern_info_8(code, PCRE2_INFO_NAMETABLE, (&mut table as *mut *const u8).cast());
    if count == 0 || table.is_null() {
        return Vec::new();
    }
    let entries = std::slice::from_raw_parts(table, count as usize * size as usize);
    let read = |entry: &[u8]| {
        let name = entry[2..].split(|byte| *byte == 0).next().unwrap_or_default();
        (String::from_utf8_lossy(name).into_owned(), usize::from(entry[0]) << 8 | entry[1] as usize)
    };
    entries.chunks(size as usize).map(read).collect()
}

fn message(error: i32) -> String {
    let mut buffer = [0_u8; 256];
    let length = unsafe { pcre2_get_error_message_8(error, buffer.as_mut_ptr(), buffer.len()) };
    String::from_utf8_lossy(&buffer[..length.max(0) as usize]).into_owned()
}

/// Searches one text, keeping PCRE2's working memory between matches.
pub struct Searcher<'t> {
    pattern: &'t Pattern,
    text: &'t str,
    found: NonNull<pcre2_match_data_8>,
    context: NonNull<pcre2_match_context_8>,
}

impl<'t> Searcher<'t> {
    pub fn new(pattern: &'t Pattern, text: &'t str) -> Self {
        unsafe {
            let found = pcre2_match_data_create_from_pattern_8(pattern.code.as_ptr(), null_mut());
            let context = pcre2_match_context_create_8(null_mut());
            let found = NonNull::new(found).expect("memory for a match");
            let context = NonNull::new(context).expect("memory for a match");
            pcre2_set_heap_limit_8(context.as_ptr(), MAX_HEAP);
            Searcher { pattern, text, found, context }
        }
    }

    /// Finds the first match at or after `from`. Gives up at `deadline`; without
    /// one, PCRE2 gives up after ten million steps from any one place.
    pub fn find(&self, from: Start, deadline: Option<Instant>) -> Result<Option<Positions>, Stop> {
        assert!(self.text.is_char_boundary(from.at));
        let empty = if from.may_be_empty { 0 } else { PCRE2_NOTEMPTY_ATSTART };
        let mut clock = deadline.map(|deadline| Clock { steps: 0, deadline });
        let result = unsafe {
            if let Some(clock) = &mut clock {
                let clock = (clock as *mut Clock).cast();
                pcre2_set_callout_8(self.context.as_ptr(), Some(check_clock), clock);
                pcre2_set_match_limit_8(self.context.as_ptr(), u32::MAX);
            }
            pcre2_match_8(
                self.pattern.code.as_ptr(),
                self.text.as_ptr(),
                self.text.len(),
                from.at,
                PCRE2_NO_UTF_CHECK | empty,
                self.found.as_ptr(),
                self.context.as_ptr(),
            )
        };
        match result {
            PCRE2_ERROR_NOMATCH => Ok(None),
            OUT_OF_TIME => Err(Stop::Time),
            error if error < 0 => Err(Stop::Other(message(error))),
            _ => Ok(Some(self.positions())),
        }
    }

    fn positions(&self) -> Positions {
        let pairs = unsafe {
            let count = pcre2_get_ovector_count_8(self.found.as_ptr()) as usize;
            std::slice::from_raw_parts(pcre2_get_ovector_pointer_8(self.found.as_ptr()), count * 2)
        };
        // \K can put the start of a match after its end.
        let read = |pair: &[usize]| (pair[0].min(pair[1]), pair[1]);
        pairs.chunks(2).map(|pair| (pair[0] != usize::MAX).then(|| read(pair))).collect()
    }
}

impl Drop for Searcher<'_> {
    fn drop(&mut self) {
        unsafe {
            pcre2_match_data_free_8(self.found.as_ptr());
            pcre2_match_context_free_8(self.context.as_ptr());
        }
    }
}

struct Clock {
    steps: u32,
    deadline: Instant,
}

/// PCRE2 calls this before each item of the pattern.
unsafe extern "C" fn check_clock(_: *mut c_void, clock: *mut c_void) -> i32 {
    let clock = &mut *clock.cast::<Clock>();
    clock.steps = clock.steps.wrapping_add(1);
    let is_late = clock.steps % STEPS_PER_CHECK == 0 && Instant::now() >= clock.deadline;
    if is_late {
        OUT_OF_TIME
    } else {
        0
    }
}
