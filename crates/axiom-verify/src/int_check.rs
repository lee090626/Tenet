//! A fast first try for bit-vector queries: the same question in integer
//! arithmetic, where Z3 handles `*` and `/` together far better.
//!
//! A query with signed operations reads every bit-vector as a signed number
//! (two's complement), any other query as an unsigned one.
//!
//! Sound: each top-level conjunct `A` becomes `exact(A) -> A_int`, where
//! `exact(A)` says no operation `A`'s value depends on wraps or divides by 0;
//! of an `if`, only the branch taken counts. A bit-vector
//! model makes every such implication true (if its operations are exact, the
//! integer values equal the bit-vector values), so integer UNSAT means
//! bit-vector UNSAT. Any other answer falls back to the bit-vector solver.

use std::collections::{HashMap, HashSet};

use z3::{
    DeclKind, Params, SatResult, Solver, Tactic,
    ast::{Ast, Bool, Dynamic, Int},
};

/// 2^width as an integer; 2^64 does not fit in a u64.
fn pow2(width: u32) -> Int {
    (1u128 << width)
        .to_string()
        .parse()
        .expect("a decimal number is a valid Z3 integer")
}

/// Bounds the integer try; nonlinear integer problems can run without end.
const TIMEOUT_MS: u32 = 1000;

pub(crate) fn proves_unsat(solver: &Solver) -> bool {
    proves_unsat_within(solver, TIMEOUT_MS)
}

/// [`proves_unsat`] for a caller with more time to spend.
pub(crate) fn proves_unsat_within(solver: &Solver, timeout_ms: u32) -> bool {
    let mut conjuncts = Vec::new();
    for assertion in solver.get_assertions() {
        flatten_and(Dynamic::from_ast(&assertion), &mut conjuncts);
    }
    let Some((ranges, implications)) = lower_all(&conjuncts, is_signed(&conjuncts)) else {
        return false;
    };
    // `Solver::new` first rewrites integers to bit-vectors, which most of
    // these questions do not need.
    let int_solver = Tactic::new("smt").solver();
    let mut params = Params::new();
    params.set_u32("timeout", timeout_ms);
    int_solver.set_params(&params);
    for range in &ranges {
        int_solver.assert(range);
    }
    for implication in &implications {
        int_solver.assert(implication);
    }
    int_solver.check() == SatResult::Unsat
}

/// Whether any part of the query is a signed operation.
fn is_signed(conjuncts: &[Dynamic]) -> bool {
    let mut seen = HashSet::new();
    let mut rest = conjuncts.to_vec();
    while let Some(expr) = rest.pop() {
        if !expr.is_app() || !seen.insert(expr.clone()) {
            continue;
        }
        if matches!(
            expr.decl().kind(),
            DeclKind::Sleq
                | DeclKind::Sgeq
                | DeclKind::Slt
                | DeclKind::Sgt
                | DeclKind::Bsdiv
                | DeclKind::BsdivI
                | DeclKind::Bsrem
                | DeclKind::BsremI
        ) {
            return true;
        }
        rest.extend(expr.children());
    }
    false
}

/// The range of every variable, and `exact(A) -> A_int` for each conjunct `A`.
/// `None` when an operation has no integer form.
fn lower_all(conjuncts: &[Dynamic], signed: bool) -> Option<(Vec<Bool>, Vec<Bool>)> {
    let mut lowering = Lowering {
        signed,
        ..Lowering::default()
    };
    let mut implications = Vec::new();
    for conjunct in conjuncts {
        lowering.exact.clear();
        lowering.memo.clear();
        let Lowered::Bool(int) = lowering.lower(conjunct)? else {
            return None;
        };
        implications.push(Bool::and(&lowering.exact).implies(&int));
    }
    Some((lowering.ranges, implications))
}

/// Z3's integer quotient, or remainder when `kind` is one.
fn divided(kind: DeclKind, left: &Int, right: &Int) -> Int {
    match kind {
        DeclKind::Burem | DeclKind::BuremI | DeclKind::Bsrem | DeclKind::BsremI => {
            left.modulo(right)
        }
        _ => left.div(right),
    }
}

fn flatten_and(expr: Dynamic, out: &mut Vec<Dynamic>) {
    if expr.is_app() && expr.decl().kind() == DeclKind::And {
        for child in expr.children() {
            flatten_and(child, out);
        }
    } else {
        out.push(expr);
    }
}

#[derive(Clone)]
enum Lowered {
    Bool(Bool),
    /// A bit-vector value as an integer, signed when [`Lowering::signed`].
    Int(Int),
}

#[derive(Default)]
struct Lowering {
    /// Whether an integer is its bit-vector's signed value.
    signed: bool,
    /// Bit-vector constants as integers, by name.
    vars: HashMap<String, Int>,
    /// Every variable is a value its width can hold.
    ranges: Vec<Bool>,
    /// Exactness conditions of the conjunct being lowered.
    exact: Vec<Bool>,
    /// Each expression lowered so far, and when its value is exact.
    memo: HashMap<Dynamic, (Lowered, Bool)>,
}

impl Lowering {
    /// One more than the largest value a bit-vector of `width` can hold.
    fn end(&self, width: u32) -> Int {
        pow2(if self.signed { width - 1 } else { width })
    }

    /// The least value a bit-vector of `width` can hold.
    fn least(&self, width: u32) -> Int {
        if self.signed {
            self.end(width).unary_minus()
        } else {
            Int::from_u64(0)
        }
    }

    /// The unsigned value of the bit-vector whose integer is `value`.
    fn unsigned(&self, value: &Int, width: u32) -> Int {
        if self.signed {
            let wrapped = Int::add(&[value, &pow2(width)]);
            value.lt(Int::from_u64(0)).ite(&wrapped, value)
        } else {
            value.clone()
        }
    }

    fn lower(&mut self, expr: &Dynamic) -> Option<Lowered> {
        let (lowered, exact) = self.lower_apart(expr)?;
        self.exact.push(exact);
        Some(lowered)
    }

    /// `expr` and when its value is exact, for the caller to add to
    /// `self.exact`: a shared expression may be needed in one place and only
    /// under a condition in another.
    fn lower_apart(&mut self, expr: &Dynamic) -> Option<(Lowered, Bool)> {
        if let Some(done) = self.memo.get(expr) {
            return Some(done.clone());
        }
        let outer = std::mem::take(&mut self.exact);
        let lowered = self.lower_new(expr);
        let inner = std::mem::replace(&mut self.exact, outer);
        let done = (lowered?, Bool::and(&inner));
        self.memo.insert(expr.clone(), done.clone());
        Some(done)
    }

    fn lower_new(&mut self, expr: &Dynamic) -> Option<Lowered> {
        if !expr.is_app() {
            return None;
        }
        let kind = expr.decl().kind();
        if let Some(bv) = expr.as_bv() {
            let width = bv.get_size();
            if width > 64 {
                return None;
            }
            if kind == DeclKind::Bnum {
                let value = bv.as_u64()?;
                return Some(Lowered::Int(if self.signed {
                    let unused = 64 - width;
                    Int::from_i64((value << unused) as i64 >> unused)
                } else {
                    Int::from_u64(value)
                }));
            }
            if kind == DeclKind::Uninterpreted && expr.num_children() == 0 {
                let name = expr.decl().name();
                let var = match self.vars.get(&name) {
                    Some(var) => var.clone(),
                    None => {
                        let var = Int::new_const(format!("int!{name}"));
                        self.ranges.push(var.ge(self.least(width)));
                        self.ranges.push(var.lt(self.end(width)));
                        self.vars.insert(name, var.clone());
                        var
                    }
                };
                return Some(Lowered::Int(var));
            }
            // `ite` takes a Bool condition, so it is lowered before the operands
            // are read as integers. Its value is that of the branch taken, so
            // the other branch may wrap: `days <= 3 -> 0` does not need `days - 3`.
            if kind == DeclKind::Ite {
                let condition = self.boolean(&expr.nth_child(0)?)?;
                let (then, then_exact) = self.lower_apart(&expr.nth_child(1)?)?;
                let (other, other_exact) = self.lower_apart(&expr.nth_child(2)?)?;
                let (Lowered::Int(then), Lowered::Int(other)) = (then, other) else {
                    return None;
                };
                self.exact.push(condition.ite(&then_exact, &other_exact));
                return Some(Lowered::Int(condition.ite(&then, &other)));
            }
            let max = Int::sub(&[self.end(width), Int::from_u64(1)]);
            let args = self.ints(expr)?;
            let value = match (kind, args.as_slice()) {
                (DeclKind::Badd, _) => Int::add(&args),
                (DeclKind::Bmul, _) => Int::mul(&args),
                (DeclKind::Bsub, [left, right]) if !self.signed => {
                    self.exact.push(left.ge(right));
                    return Some(Lowered::Int(Int::sub(&args)));
                }
                (DeclKind::Bsub, [_, _]) => Int::sub(&args),
                (DeclKind::Bneg, [value]) if self.signed => value.unary_minus(),
                (
                    DeclKind::Budiv | DeclKind::BudivI | DeclKind::Burem | DeclKind::BuremI,
                    [left, right],
                ) => {
                    self.exact.push(right.gt(Int::from_u64(0)));
                    if self.signed {
                        // A negative operand stands for a large number here.
                        self.exact.push(left.ge(Int::from_u64(0)));
                    }
                    return Some(Lowered::Int(divided(kind, left, right)));
                }
                // Signed division drops the fraction, and the remainder has the
                // sign of the left side. Z3's integer remainder is never
                // negative, which is the same thing for a left side of 0 or more.
                (
                    DeclKind::Bsdiv | DeclKind::BsdivI | DeclKind::Bsrem | DeclKind::BsremI,
                    [left, right],
                ) if self.signed => {
                    let zero = Int::from_u64(0);
                    self.exact.push(right.eq(&zero).not());
                    let mirrored = divided(kind, &left.unary_minus(), right).unary_minus();
                    left.ge(&zero).ite(&divided(kind, left, right), &mirrored)
                }
                _ => return None,
            };
            self.exact.push(value.le(&max));
            if self.signed {
                self.exact.push(value.ge(self.least(width)));
            }
            return Some(Lowered::Int(value));
        }
        let expr_bool = expr.as_bool()?;
        let lowered = match kind {
            DeclKind::True | DeclKind::False => expr_bool,
            DeclKind::Uninterpreted if expr.num_children() == 0 => expr_bool,
            DeclKind::Not => self.boolean(&expr.nth_child(0)?)?.not(),
            DeclKind::And | DeclKind::Or => {
                let parts = expr
                    .children()
                    .iter()
                    .map(|child| self.boolean(child))
                    .collect::<Option<Vec<_>>>()?;
                if kind == DeclKind::And {
                    Bool::and(&parts)
                } else {
                    Bool::or(&parts)
                }
            }
            DeclKind::Implies | DeclKind::Iff | DeclKind::Xor => {
                let left = self.boolean(&expr.nth_child(0)?)?;
                let right = self.boolean(&expr.nth_child(1)?)?;
                match kind {
                    DeclKind::Implies => left.implies(&right),
                    DeclKind::Iff => left.iff(&right),
                    _ => left.xor(&right),
                }
            }
            DeclKind::Ite => {
                let condition = self.boolean(&expr.nth_child(0)?)?;
                let then = self.boolean(&expr.nth_child(1)?)?;
                let other = self.boolean(&expr.nth_child(2)?)?;
                condition.ite(&then, &other)
            }
            DeclKind::Eq | DeclKind::Distinct if expr.num_children() == 2 => {
                let equal = match (
                    self.lower(&expr.nth_child(0)?)?,
                    self.lower(&expr.nth_child(1)?)?,
                ) {
                    (Lowered::Int(left), Lowered::Int(right)) => left.eq(&right),
                    (Lowered::Bool(left), Lowered::Bool(right)) => left.iff(&right),
                    _ => return None,
                };
                if kind == DeclKind::Eq {
                    equal
                } else {
                    equal.not()
                }
            }
            DeclKind::Uleq | DeclKind::Ugeq | DeclKind::Ult | DeclKind::Ugt => {
                let width = expr.nth_child(0)?.as_bv()?.get_size();
                let args = self.ints(expr)?;
                let [left, right] = args.as_slice() else {
                    return None;
                };
                let (left, right) = (&self.unsigned(left, width), &self.unsigned(right, width));
                match kind {
                    DeclKind::Uleq => left.le(right),
                    DeclKind::Ugeq => left.ge(right),
                    DeclKind::Ult => left.lt(right),
                    _ => left.gt(right),
                }
            }
            DeclKind::Sleq | DeclKind::Sgeq | DeclKind::Slt | DeclKind::Sgt if self.signed => {
                let args = self.ints(expr)?;
                let [left, right] = args.as_slice() else {
                    return None;
                };
                match kind {
                    DeclKind::Sleq => left.le(right),
                    DeclKind::Sgeq => left.ge(right),
                    DeclKind::Slt => left.lt(right),
                    _ => left.gt(right),
                }
            }
            _ => return None,
        };
        Some(Lowered::Bool(lowered))
    }

    fn boolean(&mut self, expr: &Dynamic) -> Option<Bool> {
        match self.lower(expr)? {
            Lowered::Bool(value) => Some(value),
            Lowered::Int(_) => None,
        }
    }

    fn ints(&mut self, expr: &Dynamic) -> Option<Vec<Int>> {
        expr.children()
            .iter()
            .map(|child| match self.lower(child)? {
                Lowered::Int(value) => Some(value),
                Lowered::Bool(_) => None,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use z3::ast::BV;

    fn bv(name: &str) -> BV {
        BV::new_const(name, 32)
    }

    #[test]
    fn proves_bounded_nonlinear_facts() {
        // up(up(t / p) / 100) * 100 * p >= t, the query that took 40 seconds as bit-vectors.
        let (t, p) = (bv("t"), bv("p"));
        let one = BV::from_u64(1, 32);
        let hundred = BV::from_u64(100, 32);
        let each = t.bvadd(&p).bvsub(&one).bvudiv(&p);
        let rounded = each
            .bvadd(&hundred)
            .bvsub(&one)
            .bvudiv(&hundred)
            .bvmul(&hundred);
        let solver = Solver::new();
        solver.assert(t.bvule(BV::from_u64(10_000_000, 32)));
        solver.assert(p.bvuge(&one));
        solver.assert(p.bvule(BV::from_u64(50, 32)));
        solver.assert(rounded.bvmul(&p).bvult(&t));
        assert!(proves_unsat(&solver));
    }

    /// `amount * (days - 3)` once `days` passes 3, and 0 before that.
    fn late_fee(amount: &BV, days: &BV) -> BV {
        let grace = BV::from_u64(3, 32);
        let fee = amount
            .bvmul(days.bvsub(&grace))
            .bvudiv(BV::from_u64(100, 32));
        days.bvule(&grace).ite(&BV::from_u64(0, 32), &fee)
    }

    #[test]
    fn a_branch_not_taken_may_wrap() {
        let (amount, a, b) = (bv("amount"), bv("a"), bv("b"));
        let solver = Solver::new();
        solver.assert(amount.bvule(BV::from_u64(10_000_000, 32)));
        solver.assert(b.bvule(BV::from_u64(365, 32)));
        solver.assert(a.bvule(&b));
        solver.assert(late_fee(&amount, &a).bvugt(late_fee(&amount, &b)));
        assert!(proves_unsat(&solver));
    }

    #[test]
    fn a_wrap_is_kept_where_its_value_is_used() {
        // The same `x - 3` is skipped by one `if` and used outside it: at
        // x = 0 it wraps to a large value, so the assertion can hold.
        let x = bv("x");
        let less = x.bvsub(BV::from_u64(3, 32));
        let small = x.bvule(BV::from_u64(3, 32));
        let guarded = small.ite(&BV::from_u64(0, 32), &less);
        for sum in [guarded.bvadd(&less), less.bvadd(&guarded)] {
            let solver = Solver::new();
            solver.assert(x.bvule(BV::from_u64(3, 32)));
            solver.assert(sum.bvugt(BV::from_u64(100, 32)));
            assert!(!proves_unsat(&solver));
            assert_eq!(solver.check(), SatResult::Sat);
        }

        // The branch taken wraps.
        let solver = Solver::new();
        let taken = small.ite(&less, &BV::from_u64(0, 32));
        solver.assert(taken.bvugt(BV::from_u64(100, 32)));
        assert!(!proves_unsat(&solver));
        assert_eq!(solver.check(), SatResult::Sat);
    }

    #[test]
    fn never_hides_a_wrapping_counterexample() {
        // x * 2 < x holds only when the product wraps; integers alone would call it impossible.
        let x = bv("x");
        let solver = Solver::new();
        solver.assert(x.bvmul(BV::from_u64(2, 32)).bvult(&x));
        assert!(!proves_unsat(&solver));
        assert_eq!(solver.check(), SatResult::Sat);

        // 0 - 1 wraps to the largest value.
        let solver = Solver::new();
        solver.assert(x.bvsub(BV::from_u64(1, 32)).bvugt(&x));
        assert!(!proves_unsat(&solver));

        // Division by 0 is all ones for bit-vectors.
        let y = bv("y");
        let solver = Solver::new();
        solver.assert(x.bvudiv(&y).bvugt(&x));
        assert!(!proves_unsat(&solver));
    }

    #[test]
    fn skips_operations_it_cannot_map() {
        let x = bv("x");
        let solver = Solver::new();
        solver.assert(x.bvand(&x).bvult(&x));
        assert!(!proves_unsat(&solver));
    }

    #[test]
    fn proves_facts_through_ite() {
        // Both branches stay in range, so `if x > 500 then x - 1 else x` is never above x.
        let x = bv("x");
        let solver = Solver::new();
        solver.assert(x.bvuge(BV::from_u64(1, 32)));
        solver.assert(x.bvule(BV::from_u64(1000, 32)));
        let picked = x
            .bvugt(BV::from_u64(500, 32))
            .ite(&x.bvsub(BV::from_u64(1, 32)), &x);
        solver.assert(picked.bvugt(&x));
        assert!(proves_unsat(&solver));
    }

    #[test]
    fn never_hides_a_wrap_in_the_taken_branch() {
        // x = 15 takes `x - 20`, which wraps to a large value.
        let x = bv("x");
        let solver = Solver::new();
        let picked = x
            .bvugt(BV::from_u64(10, 32))
            .ite(&x.bvsub(BV::from_u64(20, 32)), &x);
        solver.assert(picked.bvugt(&x));
        assert!(!proves_unsat(&solver));
        assert_eq!(solver.check(), SatResult::Sat);
    }

    #[test]
    fn signed_division_agrees_at_every_sign_and_edge() {
        // With both sides fixed, the integer path must rule out every answer
        // but the bit-vector one, and never that one.
        let (x, y) = (bv("x"), bv("y"));
        let edges = [0, 1, 2, 7, i32::MAX, -1, -2, -7, i32::MIN];
        let c = |v: i32| BV::from_i64(i64::from(v), 32);
        for left in edges {
            for right in edges {
                let defined = right != 0 && (left, right) != (i32::MIN, -1);
                for (term, answer) in [
                    (x.bvsdiv(&y), left.checked_div(right)),
                    (x.bvsrem(&y), left.checked_rem(right)),
                ] {
                    let claims = |fact: Bool| {
                        let solver = Solver::new();
                        solver.assert(x.eq(c(left)));
                        solver.assert(y.eq(c(right)));
                        solver.assert(y.bvsle(c(i32::MAX)));
                        solver.assert(&fact);
                        let claimed = proves_unsat(&solver);
                        assert!(!claimed || solver.check() == SatResult::Unsat);
                        claimed
                    };
                    if let Some(answer) = answer.filter(|_| defined) {
                        assert!(claims(term.eq(c(answer)).not()), "{left} {right}");
                        assert!(!claims(term.eq(c(answer))), "{left} {right}");
                    } else {
                        claims(term.eq(c(0)));
                        claims(term.eq(c(0)).not());
                    }
                }
            }
        }
    }

    #[test]
    fn proves_signed_facts_and_keeps_signed_wraps() {
        let (x, y) = (bv("x"), bv("y"));
        let c = |v: i64| BV::from_i64(v, 32);
        let within = |v: &BV, limit: i64| [v.bvsge(c(-limit)), v.bvsle(c(limit))];
        let claims = |facts: &[Bool]| {
            let solver = Solver::new();
            for fact in facts {
                solver.assert(fact);
            }
            proves_unsat(&solver)
        };
        // x * y / 100 stays within the product's limits.
        let part = x.bvmul(&y).bvsdiv(c(100));
        let mut facts = [within(&x, 10_000), within(&y, 100)].concat();
        facts.push(part.bvsgt(c(10_000)));
        assert!(claims(&facts));
        // The largest number plus 1 is negative, and so is minus the smallest.
        assert!(!claims(&[x.bvsge(c(0)), x.bvadd(c(1)).bvslt(c(0))]));
        assert!(!claims(&[x.bvslt(c(0)), x.bvneg().bvslt(c(0))]));
        // -1 is the largest number to an unsigned comparison.
        assert!(!claims(&[x.bvslt(c(0)), x.bvugt(c(5))]));
        assert!(claims(&[x.bvslt(c(0)), x.bvult(c(5))]));
    }

    /// Random queries, and the least number of them the integer path must claim.
    const QUERIES: usize = 6000;
    const CLAIMS: usize = 100;

    fn xorshift(state: &mut u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    }

    fn random_term(state: &mut u64, vars: &[BV], depth: u32) -> BV {
        const CONSTANTS: [u64; 8] = [0, 1, 2, 3, 7, 100, 0x8000_0000, 0xFFFF_FFFF];
        if depth == 0 || xorshift(state) % 10 < 3 {
            return if xorshift(state).is_multiple_of(2) {
                vars[(xorshift(state) % 2) as usize].clone()
            } else {
                let value = CONSTANTS[(xorshift(state) % 8) as usize];
                BV::from_u64(value, 32)
            };
        }
        let left = random_term(state, vars, depth - 1);
        let right = random_term(state, vars, depth - 1);
        match xorshift(state) % 32 {
            0 => left.bvadd(&right),
            1 => left.bvsub(&right),
            2 => left.bvmul(&right),
            3 => left.bvudiv(&right),
            4 => left.bvurem(&right),
            5 => random_formula(state, vars, depth - 1).ite(&left, &right),
            // No integer form: the whole query is left to the bit-vector solver.
            6 => left.bvand(&right),
            7 => left.bvor(&right),
            8 => left.bvxor(&right),
            9..=12 => left.bvsdiv(&right),
            13..=16 => left.bvsrem(&right),
            17..=18 => left.bvneg(),
            19..=22 => left.bvudiv(&right),
            23..=25 => left.bvurem(&right),
            26..=28 => left.bvadd(&right),
            _ => left.bvsub(&right),
        }
    }

    fn random_formula(state: &mut u64, vars: &[BV], depth: u32) -> Bool {
        let left = random_term(state, vars, depth);
        let right = random_term(state, vars, depth);
        match xorshift(state) % 7 {
            0 => left.bvult(&right),
            1 => left.bvule(&right),
            2 => left.bvugt(&right),
            3 => left.bvuge(&right),
            4 => left.eq(&right),
            5 => left.bvslt(&right),
            _ => left.bvsge(&right),
        }
    }

    #[test]
    fn never_overclaims_unsat_on_random_queries() {
        // Audit probe: every UNSAT claim made by the integer path must be a
        // real bit-vector UNSAT, checked here by the bit-vector solver itself.
        // It decides only the claimed queries: the others need no check.
        let mut state = 0x2545_F491_4F6C_DD1D_u64;
        let (x, y) = (bv("x"), bv("y"));
        let vars = [x.clone(), y.clone()];
        let mut claimed = 0;
        for case in 0..QUERIES {
            let solver = Solver::new();
            if xorshift(&mut state).is_multiple_of(2) {
                let limit = xorshift(&mut state) % 5000;
                solver.assert(x.bvule(BV::from_u64(limit, 32)));
            }
            for _ in 0..(1 + xorshift(&mut state) % 3) {
                solver.assert(random_formula(&mut state, &vars, 3));
            }
            if proves_unsat_within(&solver, 100) {
                claimed += 1;
                assert_eq!(
                    solver.check(),
                    SatResult::Unsat,
                    "case {case}: integer path claimed UNSAT for a satisfiable query: {:?}",
                    solver.get_assertions()
                );
            }
        }
        eprintln!("int path claimed UNSAT {claimed} of {QUERIES} times");
        // Claims are what this test checks; without them it says nothing.
        assert!(claimed >= CLAIMS, "too few claims: {claimed}");
    }

    #[test]
    fn never_overclaims_unsat_across_the_wrap() {
        // Each query: (bounds and facts, expected bit-vector answer).
        let (x, y) = (bv("x"), bv("y"));
        let c = |v: u64| BV::from_u64(v, 32);
        let cases: Vec<(Vec<Bool>, SatResult)> = vec![
            // exact products: integer answer equals bit-vector answer
            (
                vec![
                    x.bvule(c(1000)),
                    y.bvule(c(1000)),
                    x.bvmul(&y).bvugt(c(1_000_000)),
                ],
                SatResult::Unsat,
            ),
            (
                vec![x.bvule(c(100)), x.bvmul(&x).bvmul(&x).bvugt(c(1_000_000))],
                SatResult::Unsat,
            ),
            (
                vec![x.bvule(c(65535)), x.bvmul(&x).bvugt(c(4_294_967_295))],
                SatResult::Unsat,
            ),
            // one past the largest exact square: wraps to 0, so SAT
            (
                vec![x.bvule(c(65536)), x.bvuge(c(2)), x.bvmul(&x).bvult(&x)],
                SatResult::Sat,
            ),
            // division and remainder by a positive divisor
            (
                vec![x.bvule(c(100)), y.bvuge(c(1)), x.bvudiv(&y).bvugt(&x)],
                SatResult::Unsat,
            ),
            (
                vec![x.bvule(c(100)), y.bvuge(c(1)), x.bvurem(&y).bvugt(&x)],
                SatResult::Unsat,
            ),
            // division by 0 is all ones, so this is SAT
            (
                vec![x.bvule(c(100)), y.eq(c(0)), x.bvudiv(&y).bvugt(&x)],
                SatResult::Sat,
            ),
            // subtraction that may wrap
            (
                vec![x.bvule(c(10)), y.bvule(c(10)), x.bvsub(&y).bvugt(&x)],
                SatResult::Sat,
            ),
            (
                vec![
                    x.bvule(c(10)),
                    y.bvule(c(10)),
                    y.bvule(&x),
                    x.bvsub(&y).bvugt(&x),
                ],
                SatResult::Unsat,
            ),
        ];
        for (index, (facts, expected)) in cases.iter().enumerate() {
            let solver = Solver::new();
            for fact in facts {
                solver.assert(fact);
            }
            let direct = solver.check();
            assert_eq!(direct, *expected, "case {index}: bit-vector answer");
            if proves_unsat(&solver) {
                assert_eq!(
                    direct,
                    SatResult::Unsat,
                    "case {index}: integer path overclaims"
                );
            }
        }
    }
}
