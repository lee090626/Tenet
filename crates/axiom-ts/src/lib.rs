//! Reads TypeScript for `axiom-prove`: plain functions that compute whole
//! numbers, and the policies written about them.

mod code;
mod read;
mod run;
mod translate;

pub use code::{Problem, Ty};
pub use run::{Call, Ran, Value};
pub use translate::{Change, Code, Input, Policy, Report, STACK_BYTES, Verdict};

/// `Number.MAX_SAFE_INTEGER`: up to here a `number` counts whole numbers exactly.
pub const LIMIT: i64 = (1 << 53) - 1;
