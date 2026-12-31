//! DTL, the Data Transformation Language.
//!
//! [`Engine::apply`] runs a transform, or a single expression, on some input.

mod desk;
mod engine;
mod error;
mod expression;
mod helper;
mod options;
mod parallel;
mod regex;
mod run;
mod size;
mod transform;

pub use dtl_syntax as syntax;
pub use dtl_values as values;
pub use dtl_values::Value;
pub use engine::{Engine, Worker, ZoneLookup};
pub use error::Error;
pub use helper::Helper;
pub use options::{Options, Settings};
pub use run::Context;
pub use transform::MAX_DATA_DEPTH;

/// The version of this crate. A package for another language has its own version, and can
/// show this one too.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
