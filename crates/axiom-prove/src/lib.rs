//! Proves policies about code that is already written in another language.
//!
//! A reader (`axiom-ts` for TypeScript) turns a policy and the functions it
//! calls into a [`Graph`]: what each value is, when the code refuses its
//! input, and what must be true for the arithmetic to be exact. Everything
//! here is the same for every language. What a language's numbers can hold is
//! the reader's to say ([`Graph::new`]).

mod decide;
mod emit;
mod graph;
mod hunt;
mod ranges;

pub use decide::{Answer, Comparison, Decision, compare, decide};
pub use graph::{Cmp, Graph, Id, Mark, Need, Node, Op, Site};
