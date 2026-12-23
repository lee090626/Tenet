//! Limits on Z3's work, counted in Z3's own steps.
//!
//! A limit in seconds makes the answer depend on the computer: a proof that
//! ends in time on a fast one does not on a slow one. Z3 counts the same steps
//! for the same question everywhere, so these limits stop at the same place.
//! Callers still name a limit in milliseconds, as how long that much work
//! takes on an ordinary computer; no clock is read.

use std::cell::Cell;

use z3::{Params, SatResult, Solver, StatisticsValue};

/// About what one core of an ordinary computer does in a millisecond.
const STEPS_PER_MS: u32 = 2000;

/// Z3 reads 0 as "no limit".
const NO_LIMIT: u32 = 0;

fn set(solver: &Solver, steps: u32) {
    let mut params = Params::new();
    params.set_u32("rlimit", steps);
    solver.set_params(&params);
}

/// Gives each later check of `solver` about `ms` milliseconds of work.
pub(crate) fn limit(solver: &Solver, ms: u32) {
    set(solver, ms.saturating_mul(STEPS_PER_MS).max(1));
}

pub(crate) fn no_limit(solver: &Solver) {
    set(solver, NO_LIMIT);
}

/// The steps this thread's Z3 has done since it started.
fn done(solver: &Solver) -> u32 {
    match solver.get_statistics().value("rlimit count") {
        Some(StatisticsValue::UInt(count)) => count,
        _ => 0,
    }
}

/// Work that several checks share.
pub(crate) struct Budget {
    left: Cell<u32>,
}

impl Budget {
    pub(crate) fn new(ms: u32) -> Self {
        Self {
            left: Cell::new(ms.saturating_mul(STEPS_PER_MS)),
        }
    }

    /// Whether the assertions can hold, or why Z3 cannot tell with what is left.
    pub(crate) fn check(&self, solver: &Solver) -> Result<bool, String> {
        let left = self.left.get();
        if left == 0 {
            return Err("the work limit is used up".into());
        }
        set(solver, left);
        let before = done(solver);
        let answer = solver.check();
        self.left
            .set(left.saturating_sub(done(solver).wrapping_sub(before)));
        match answer {
            SatResult::Sat => Ok(true),
            SatResult::Unsat => Ok(false),
            SatResult::Unknown => Err(unknown(solver)),
        }
    }
}

/// Why Z3 answered "unknown", for a user.
pub(crate) fn unknown(solver: &Solver) -> String {
    match solver.get_reason_unknown().as_deref() {
        None => "solver unknown".into(),
        Some(reason) if reason.contains("resource limit") || reason.contains("canceled") => {
            "it needs more work than the limit allows".into()
        }
        Some(reason) => reason.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use z3::ast::{BV, Bool};

    /// A division question Z3 cannot settle quickly.
    fn hard(solver: &Solver) {
        let (a, b) = (BV::new_const("a", 32), BV::new_const("b", 32));
        let number = |n| BV::from_u64(n, 32);
        solver.assert(Bool::and(&[
            &b.bvugt(number(3)),
            &a.bvult(number(10_000_000)),
            &b.bvult(number(400)),
            &a.bvudiv(&b).bvmul(&b).bvugt(&a),
        ]));
    }

    /// The point of counting steps: a second run stops at the same step.
    #[test]
    fn a_limited_check_stops_at_the_same_step_every_time() {
        let run = || {
            std::thread::spawn(|| {
                let solver = Solver::new();
                hard(&solver);
                limit(&solver, 50);
                let answer = solver.check();
                (answer, done(&solver), unknown(&solver))
            })
            .join()
            .unwrap()
        };
        let first = run();
        assert_eq!(first.0, SatResult::Unknown);
        assert_eq!(first.2, "it needs more work than the limit allows");
        assert_eq!(first, run());
    }

    #[test]
    fn checks_share_a_budget_and_stop_when_it_is_used_up() {
        let budget = Budget::new(50);
        let solver = Solver::new();
        hard(&solver);
        assert!(budget.check(&solver).is_err());
        assert_eq!(
            budget.check(&Solver::new()),
            Err("the work limit is used up".into())
        );
    }

    #[test]
    fn a_check_leaves_the_rest_of_the_budget() {
        let budget = Budget::new(50);
        let solver = Solver::new();
        solver.assert(BV::new_const("a", 32).bvugt(BV::from_u64(3, 32)));
        assert_eq!(budget.check(&solver), Ok(true));
        assert!(budget.left.get() > 49 * STEPS_PER_MS);
    }
}
