//! Data that stays with the host (`host_control`), and is read when it is
//! needed.

mod cache;
mod source;

pub use source::{Remote, Source, Stop};

use crate::Value;
use std::sync::Arc;

/// One step on the way from the top of the input to some data.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Step {
    /// A position in a list.
    Index(usize),
    /// A field of an object.
    Key(Arc<str>),
}

/// What a host gives when it is asked for some data.
#[derive(Debug)]
pub enum Reply {
    /// The data itself. This can be a whole list or object, when it is small or
    /// most of it will be needed: then nothing inside it is asked for.
    /// `Undefined` means that there is nothing here.
    Value(Value),
    /// A list, whose items will be asked for one at a time.
    Array { length: usize },
    /// An object, whose fields will be asked for one at a time.
    Object,
}

/// A program that keeps the input, and reads parts of it for DTL.
///
/// The data must not change during a run. A path is empty for the input itself,
/// and otherwise leads through lists and objects that the host has described.
///
/// An error is for data that could not be read, for example after a lost
/// connection. It stops the run. Data that is not there is `Undefined`.
pub trait Host: Send + Sync {
    fn read(&self, path: &[Step]) -> Result<Reply, String>;

    /// The keys of an object, in order.
    fn keys(&self, path: &[Step]) -> Result<Vec<Arc<str>>, String>;
}
