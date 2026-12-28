//! The C interface. `include/dtl.h` describes every function; the comments here
//! are only about how they are made.
//!
//! These functions translate, and contain no DTL rules. A pointer from C is
//! trusted to be NULL or valid, as the header requires.
#![allow(clippy::missing_safety_doc)]

mod engine;
mod error;
mod helper;
mod host;
mod options;
mod value;

pub use engine::*;
pub use error::*;
pub use helper::*;
pub use host::*;
pub use options::*;
pub use value::*;

use dtl::Value;
use std::panic::{catch_unwind, AssertUnwindSafe};

#[no_mangle]
pub extern "C" fn dtl_version() -> *const std::ffi::c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast()
}

/// Hands something to C, which gives it back to a `_free` function.
fn give<T>(thing: T) -> *mut T {
    Box::into_raw(Box::new(thing))
}

/// Takes back something that `give` made.
unsafe fn take<T>(pointer: *mut T) -> Option<T> {
    (!pointer.is_null()).then(|| *Box::from_raw(pointer))
}

unsafe fn slice<'a>(start: *const u8, length: usize) -> &'a [u8] {
    if start.is_null() || length == 0 {
        &[]
    } else {
        std::slice::from_raw_parts(start, length)
    }
}

unsafe fn text<'a>(start: *const u8, length: usize) -> Option<&'a str> {
    std::str::from_utf8(slice(start, length)).ok()
}

static UNDEFINED: Value = Value::Undefined;

unsafe fn value<'a>(pointer: *const Value) -> &'a Value {
    pointer.as_ref().unwrap_or(&UNDEFINED)
}

/// Runs Rust code that might panic, which must not reach C.
fn contain<T>(body: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(body)).ok()
}
