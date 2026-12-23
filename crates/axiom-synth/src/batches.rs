//! The candidates the bounded search tries, batch by batch. A batch is held as
//! shapes over shared operand lists, so a caller can reject a candidate from
//! its operands' values without building it.

use std::ops::ControlFlow;
use std::time::{Duration, Instant};

use axiom_ami::Expr;

use crate::{dedupe_and_cap, timed_out};

/// The `instruction_cost` of every candidate in each batch, except array reads,
/// which each batch repeats from the first one.
pub(crate) const BATCH_COST: [usize; 6] = [1, 3, 6, 6, 11, 5];

/// Builds one candidate from its operands.
pub(crate) type Shape = fn(&[&Expr]) -> Expr;

fn pair(operands: &[&Expr]) -> (Box<Expr>, Box<Expr>) {
    (Box::new(operands[0].clone()), Box::new(operands[1].clone()))
}

macro_rules! binary_shapes {
    ($($node:ident),*) => {
        &[$(|operands| {
            let (lhs, rhs) = pair(operands);
            Expr::$node(lhs, rhs)
        }),*]
    };
}

const ITSELF: &[Shape] = &[|operands| operands[0].clone()];
const OPERATORS: &[Shape] = binary_shapes!(Shl, Mul, Add, Sub, BitAnd, BitOr, BitXor);
const COMPARISONS: &[Shape] = binary_shapes!(Gt, Ge, Lt, Le);
const SELECT: &[Shape] = &[|operands| Expr::Select {
    condition: Box::new(operands[0].clone()),
    then_branch: Box::new(operands[1].clone()),
    else_branch: Box::new(operands[2].clone()),
}];

/// Every shape on every choice of one operand per list. Distinct operands give
/// distinct candidates.
pub(crate) struct Family {
    pub(crate) shapes: &'static [Shape],
    pub(crate) operands: Vec<Vec<Expr>>,
}

impl Family {
    /// Visits `(shape, chosen operands)` in the search's order: the first list
    /// outermost, the shapes innermost.
    pub(crate) fn visit<B>(
        &self,
        mut visit: impl FnMut(usize, &[usize]) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        if self.operands.iter().any(Vec::is_empty) {
            return ControlFlow::Continue(());
        }
        let mut choice = vec![0; self.operands.len()];
        loop {
            for shape in 0..self.shapes.len() {
                visit(shape, &choice)?;
            }
            // The next choice, counting up from the last list.
            let mut list = choice.len();
            loop {
                if list == 0 {
                    return ControlFlow::Continue(());
                }
                list -= 1;
                choice[list] += 1;
                if choice[list] < self.operands[list].len() {
                    break;
                }
                choice[list] = 0;
            }
        }
    }

    pub(crate) fn build(&self, shape: usize, choice: &[usize]) -> Expr {
        let operands: Vec<&Expr> = self
            .operands
            .iter()
            .zip(choice)
            .map(|(list, index)| &list[*index])
            .collect();
        self.shapes[shape](&operands)
    }
}

/// The first `limit` candidates of the families, or those built before the timeout.
pub(crate) fn build_all(
    families: &[Family],
    limit: usize,
    started: Instant,
    timeout: Option<Duration>,
) -> Vec<Expr> {
    let mut candidates = Vec::new();
    if limit == 0 {
        return candidates;
    }
    for family in families {
        let stopped = family.visit(|shape, choice| {
            if timed_out(started, timeout) {
                return ControlFlow::Break(());
            }
            candidates.push(family.build(shape, choice));
            if candidates.len() == limit {
                return ControlFlow::Break(());
            }
            ControlFlow::Continue(())
        });
        if stopped.is_break() {
            break;
        }
    }
    candidates
}

/// The candidates of one batch, in the search's order. `limit` also caps every
/// operand list.
pub(crate) fn batch(
    index: usize,
    argument_count: usize,
    limit: usize,
    started: Instant,
    timeout: Option<Duration>,
) -> Vec<Family> {
    let build = |families: &[Family]| build_all(families, limit, started, timeout);
    let args: Vec<Expr> = (0..argument_count.min(limit))
        .map(|index| Expr::Arg(index as u8))
        .collect();
    let constants = || (0..=16).map(Expr::Const);
    let family = |shapes, operands| Family { shapes, operands };
    // ponytail: constants stay in the small 0..=16 seed set; widen after benchmarks.
    let base = || {
        let base = args.iter().cloned().chain(constants());
        base.take(limit).collect::<Vec<_>>()
    };
    let conditions = || build(&[family(COMPARISONS, vec![args.clone(), args.clone()])]);
    match index {
        0 => vec![family(ITSELF, vec![base()])],
        1 => vec![family(OPERATORS, vec![base(), base()])],
        2 => vec![family(
            SELECT,
            vec![conditions(), args.clone(), args.clone()],
        )],
        3 => {
            let mut comparisons = Vec::new();
            for arg in &args {
                for constant in constants() {
                    if comparisons.len() >= limit {
                        break;
                    }
                    for operands in [[arg, &constant], [&constant, arg]] {
                        comparisons.extend(COMPARISONS.iter().map(|shape| shape(&operands)));
                    }
                }
            }
            let values: Vec<Expr> = args.iter().cloned().chain(constants()).collect();
            vec![family(SELECT, vec![comparisons, values.clone(), values])]
        }
        // ponytail: one nested select and parameter-only branches; add deeper trees after benchmarks.
        4 => {
            let inner = build(&batch(2, argument_count, limit, started, timeout));
            vec![family(SELECT, vec![conditions(), args.clone(), inner])]
        }
        // ponytail: cap depth-two enumeration; raise the bound after measuring real workloads.
        5 => {
            let depth_one = build(&batch(1, argument_count, limit, started, timeout));
            vec![
                family(OPERATORS, vec![depth_one.clone(), base()]),
                family(OPERATORS, vec![base(), depth_one]),
            ]
        }
        _ => unreachable!("fixed synthesis batch index"),
    }
}

/// The batch's candidates, built. Only the operators' batches can hold both
/// `a + b` and `b + a`; the first batch of them is returned with both.
pub(crate) fn batch_candidates(
    index: usize,
    argument_count: usize,
    limit: usize,
    started: Instant,
    timeout: Option<Duration>,
) -> Vec<Expr> {
    let families = batch(index, argument_count, limit, started, timeout);
    let candidates = build_all(&families, limit, started, timeout);
    if index == 5 {
        dedupe_and_cap(candidates, limit)
    } else {
        candidates
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The search skips a batch by its cost, and tells candidates apart by how
    /// they were chosen, so both must hold for every candidate.
    #[test]
    fn batches_hold_distinct_candidates_of_the_stated_cost() {
        for (index, cost) in BATCH_COST.into_iter().enumerate() {
            for arguments in [0, 1, 2, 3, 6] {
                let candidates = build_all(
                    &batch(index, arguments, 20_000, Instant::now(), None),
                    20_000,
                    Instant::now(),
                    None,
                );
                assert!(
                    candidates
                        .iter()
                        .all(|candidate| axiom_wasm::instruction_cost(candidate) == cost),
                    "batch {index}"
                );
                // The two halves of the last batch are told apart only once built.
                if index != 5 {
                    let distinct: std::collections::HashSet<_> = candidates.iter().collect();
                    assert_eq!(distinct.len(), candidates.len(), "batch {index}");
                }
            }
        }
    }
}
