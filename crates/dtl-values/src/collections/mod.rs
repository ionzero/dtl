//! Arrays and objects.
//!
//! Their contents can be here, or still with the host. Nothing outside this
//! module can tell the difference, except by asking `is_complete()`.

mod array;
mod field_list;
mod object;

pub use array::Array;
pub use object::Object;

use crate::Value;

/// What is known about the contents without looking through them.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Inside {
    /// How many levels of lists and objects there are.
    pub depth: usize,
    /// The size of everything that is here.
    pub size: usize,
    /// Whether anything is still with the host.
    pub has_remote: bool,
}

/// For contents that are all with the host.
const REMOTE: Inside = Inside { depth: 0, size: 0, has_remote: true };

impl Inside {
    fn add(&mut self, key_length: usize, value: &Value) {
        self.depth = self.depth.max(value.depth() + 1);
        self.size = self.size.saturating_add(value.size()).saturating_add(key_length);
        self.has_remote |= !value.is_complete();
    }
}
