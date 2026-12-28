//! What DTL values are, and how one type becomes another.
//!
//! This crate holds the rules that every operator and helper shares: the
//! types, arithmetic, truth, coercion, equality and order.

pub mod bytes;
mod coerce;
mod collections;
mod compare;
pub mod host;
mod json;
mod number;
mod value;

pub use coerce::{Coerced, Coercer, CoercionError};
pub use collections::{Array, Object};
pub use compare::{compare, default_order, equal};
pub use json::{from_json, to_json};
pub use number::{Number, MAX_DIGITS};
pub use value::{Kind, Regex, Value, VALUE_SIZE};
