//! Decides a promise: a condition that must hold for every input a contract
//! accepts. The contract answers 1 where the condition holds and 0 elsewhere.
//!
//! A broken promise is mostly broken for many inputs, and trying inputs finds
//! one in milliseconds where Z3 may take minutes. A search can only miss: a
//! promise holds when Z3 proves it, never because no input was found.

use axiom_ami::Expr;
use axiom_parser::{BinaryOp, Contract, SpecExpr, Type, typed};
use z3::{
    Params, SatResult, Solver,
    ast::{BV, Bool},
};

use crate::{
    Width, bits, constrain_bool_parameters, contract_inputs, int_check, lower, mask, model_inputs,
    preconditions_to_bool, symbolic,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Proven for every accepted input.
    Holds,
    /// An accepted input for which the condition does not hold.
    Broken(Vec<u64>),
    /// Proven: no input is accepted, so nothing was promised.
    NoInput,
    /// Neither proven nor broken, and why.
    Unknown(String),
}

/// What the search may spend, counted in expression nodes and not in time, so
/// that it finds the same input on every machine. Most inputs reach only a few
/// nodes, as they are refused or take one branch.
const SEARCH_NODES: usize = 4_000_000_000;
const SEARCH_TRIES: usize = 2_000_000;
/// The integer proof gets this share of the time; it decides nearly every
/// promise that holds.
const INT_SHARE: u32 = 2;

/// Decides the promise `contract` states, within `timeout_ms` for each proof.
///
/// On a thread of its own, so in a Z3 context of its own: what Z3 proved
/// before in a context changes how long the next proof takes, and a promise
/// would be proven or not depending on which ones were checked before it.
pub fn check(contract: &Contract, timeout_ms: u32) -> Result<Outcome, String> {
    std::thread::scope(|scope| {
        scope
            .spawn(|| check_here(contract, timeout_ms))
            .join()
            .map_err(|_| "the check stopped unexpectedly".to_string())?
    })
}

fn check_here(contract: &Contract, timeout_ms: u32) -> Result<Outcome, String> {
    let _width = Width::of(contract);
    let mut search = Search::new(contract)?;
    // A short search first: it finds nearly every broken promise. The long
    // one is only for promises the integer proof does not settle.
    if let Some(inputs) = search.run(search.tries / 10) {
        return Ok(Outcome::Broken(inputs));
    }
    let args: Vec<BV> = contract
        .params
        .iter()
        .map(|_| BV::fresh_const("input", bits()))
        .collect();
    let unused = BV::fresh_const("result", bits());
    let accepts = preconditions_to_bool(contract, &args, &unused)?;
    if !search.accepted_any {
        match find(contract, &args, &[&accepts], timeout_ms)? {
            Found::None => return Ok(Outcome::NoInput),
            Found::At(_) => {}
            Found::Unknown(reason) => {
                return Ok(Outcome::Unknown(format!(
                    "cannot tell whether any input is accepted: {reason}"
                )));
            }
        }
    }
    let inputs = contract_inputs(contract, &args, &unused);
    let answer = symbolic::value(answer(contract)?, &inputs, Some(&contract.return_type))?;
    let broken = symbolic::as_word(&answer.value)?.eq(BV::from_u64(0, bits()));
    if proves_none(contract, &args, &[&accepts, &broken], timeout_ms) {
        return Ok(Outcome::Holds);
    }
    if let Some(inputs) = search.run(search.tries) {
        return Ok(Outcome::Broken(inputs));
    }
    Ok(
        match find(contract, &args, &[&accepts, &broken], timeout_ms)? {
            Found::None => Outcome::Holds,
            Found::At(inputs) => Outcome::Broken(search.nearest_zero(inputs)),
            Found::Unknown(reason) => Outcome::Unknown(reason),
        },
    )
}

/// The value of `expr`, written over the inputs of `contract`, for `inputs`.
pub fn evaluate(contract: &Contract, expr: &SpecExpr, inputs: &[u64]) -> Result<u64, String> {
    let _width = Width::of(contract);
    lowered(contract, expr)?.try_eval_bits(inputs, bits())
}

fn answer(contract: &Contract) -> Result<&SpecExpr, String> {
    contract
        .result_value()
        .ok_or_else(|| format!("{} has no condition to check", contract.name))
}

fn lowered(contract: &Contract, expr: &SpecExpr) -> Result<Expr, String> {
    let term = typed::elaborate(expr, &contract.named_params(), None)?
        .term
        .ok_or("a promise cannot compare lists or records")?;
    lower::implementation(&term, contract)
}

enum Found {
    None,
    At(Vec<u64>),
    Unknown(String),
}

fn solver(contract: &Contract, args: &[BV], facts: &[&Bool]) -> Solver {
    let solver = Solver::new();
    constrain_bool_parameters(&solver, contract, args);
    for fact in facts {
        solver.assert(*fact);
    }
    solver
}

fn proves_none(contract: &Contract, args: &[BV], facts: &[&Bool], timeout_ms: u32) -> bool {
    int_check::proves_unsat_within(&solver(contract, args, facts), timeout_ms / INT_SHARE)
}

/// An input for which every fact holds.
fn find(
    contract: &Contract,
    args: &[BV],
    facts: &[&Bool],
    timeout_ms: u32,
) -> Result<Found, String> {
    let solver = solver(contract, args, facts);
    let mut params = Params::new();
    params.set_u32("timeout", timeout_ms);
    solver.set_params(&params);
    Ok(match solver.check() {
        SatResult::Unsat => Found::None,
        SatResult::Sat => Found::At(model_inputs(&solver, args)?),
        SatResult::Unknown => Found::Unknown(
            solver
                .get_reason_unknown()
                .unwrap_or_else(|| "solver unknown".to_string()),
        ),
    })
}

/// Tries inputs where rules change their answer: near the numbers written in
/// the contract, at the ends of each range, near another input, and at random.
struct Search {
    requires: Vec<Expr>,
    holds: Expr,
    ranges: Vec<(i128, i128)>,
    numbers: Vec<i128>,
    /// xorshift state: fixed, so a run repeats exactly.
    random: u64,
    tries: usize,
    accepted_any: bool,
}

impl Search {
    fn new(contract: &Contract) -> Result<Self, String> {
        let requires = contract
            .requires
            .iter()
            .map(|clause| lowered(contract, clause))
            .collect::<Result<Vec<_>, _>>()?;
        let answer = answer(contract)?;
        let holds = lowered(contract, answer)?;
        let mut numbers = vec![0, 1];
        for expr in contract.requires.iter().chain([answer]) {
            written_numbers(expr, &mut numbers);
        }
        numbers.sort_unstable();
        numbers.dedup();
        let ranges = contract
            .params
            .iter()
            .map(|param| {
                let mut range = match param.ty {
                    Type::Bool => (0, 1),
                    _ => axiom_parser::word_range(param.ty == Type::I32, contract.wide),
                };
                for clause in &contract.requires {
                    narrow(clause, &param.name, &mut range);
                }
                range
            })
            .collect();
        let nodes = requires
            .iter()
            .chain([&holds])
            .map(node_count)
            .sum::<usize>();
        Ok(Self {
            requires,
            holds,
            ranges,
            numbers,
            random: 0x9E37_79B9_7F4A_7C15,
            tries: (SEARCH_NODES / nodes.max(1)).min(SEARCH_TRIES),
            accepted_any: false,
        })
    }

    fn next(&mut self) -> u64 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        self.random
    }

    fn accepts(&self, inputs: &[u64]) -> bool {
        self.requires
            .iter()
            .all(|clause| matches!(clause.try_eval_bits(inputs, bits()), Ok(1)))
    }

    fn breaks(&self, inputs: &[u64]) -> bool {
        self.accepts(inputs) && matches!(self.holds.try_eval_bits(inputs, bits()), Ok(0))
    }

    fn run(&mut self, tries: usize) -> Option<Vec<u64>> {
        // An empty range means no input; Z3 is asked to confirm it.
        if self.ranges.iter().any(|(low, high)| low > high) {
            return None;
        }
        let mut values: Vec<i128> = Vec::with_capacity(self.ranges.len());
        let mut inputs: Vec<u64> = Vec::with_capacity(self.ranges.len());
        for _ in 0..tries {
            values.clear();
            for index in 0..self.ranges.len() {
                let value = self.pick(index, &values);
                values.push(value);
            }
            inputs.clear();
            inputs.extend(values.iter().map(|value| word(*value)));
            if !self.accepts(&inputs) {
                continue;
            }
            self.accepted_any = true;
            if matches!(self.holds.try_eval_bits(&inputs, bits()), Ok(0)) {
                return Some(self.nearest_zero(inputs));
            }
        }
        None
    }

    fn pick(&mut self, index: usize, earlier: &[i128]) -> i128 {
        let (low, high) = self.ranges[index];
        let choice = self.next();
        let roll = i128::from(self.next());
        let beside = i128::from(self.next() % 3) - 1;
        let zero = 0.clamp(low, high);
        let value = match choice % 5 {
            0 => low + roll % (high - low + 1),
            1 => self.numbers[(roll % self.numbers.len() as i128) as usize] + beside,
            // Any size of number equally often, so small ones are tried too.
            2 => {
                let size = roll % (1i128 << ((choice >> 8) % 64));
                if (choice >> 16).is_multiple_of(2) {
                    zero + size
                } else {
                    zero - size
                }
            }
            3 if !earlier.is_empty() => earlier[(roll % earlier.len() as i128) as usize] + beside,
            _ => [low, high][(roll % 2) as usize],
        };
        value.clamp(low, high)
    }

    /// `inputs` with each input as near to 0 as halving finds while the
    /// promise stays broken, so the example shown is easy to follow.
    fn nearest_zero(&self, mut inputs: Vec<u64>) -> Vec<u64> {
        loop {
            let before = inputs.clone();
            for index in 0..inputs.len() {
                let (low, high) = self.ranges[index];
                let zero = 0.clamp(low, high.max(low));
                // Every move halves the way to a value known to break it.
                let mut works = value(inputs[index], low < 0);
                let mut fails = zero;
                inputs[index] = word(zero);
                if self.breaks(&inputs) {
                    continue;
                }
                while (works - fails).abs() > 1 {
                    let middle = fails + (works - fails) / 2;
                    inputs[index] = word(middle);
                    if self.breaks(&inputs) {
                        works = middle;
                    } else {
                        fails = middle;
                    }
                }
                inputs[index] = word(works);
            }
            if inputs == before {
                return inputs;
            }
        }
    }
}

/// `value` as the word the evaluators take.
fn word(value: i128) -> u64 {
    value as u64 & mask()
}

fn value(word: u64, signed: bool) -> i128 {
    if signed && word >> (bits() - 1) == 1 {
        i128::from(word) - (1i128 << bits())
    } else {
        i128::from(word)
    }
}

fn node_count(expr: &Expr) -> usize {
    1 + expr.children().map(node_count).sum::<usize>()
}

fn written_numbers(expr: &SpecExpr, numbers: &mut Vec<i128>) {
    if let SpecExpr::Number(number) = expr {
        numbers.push(i128::from(*number));
        numbers.push(-i128::from(*number));
    }
    for child in expr.children() {
        written_numbers(child, numbers);
    }
}

/// Narrows `range` by the limits `clause` puts on the input `name`. A limit
/// it does not recognize only makes the search try inputs that are refused.
fn narrow(clause: &SpecExpr, name: &str, range: &mut (i128, i128)) {
    let SpecExpr::Binary(op, left, right) = clause else {
        return;
    };
    if *op == BinaryOp::And {
        narrow(left, name, range);
        narrow(right, name, range);
        return;
    }
    let (SpecExpr::Ident(input), SpecExpr::Number(number)) = (&**left, &**right) else {
        return;
    };
    if input != name {
        return;
    }
    let number = i128::from(*number);
    match op {
        BinaryOp::Le => range.1 = range.1.min(number),
        BinaryOp::Lt => range.1 = range.1.min(number - 1),
        BinaryOp::Ge => range.0 = range.0.max(number),
        BinaryOp::Gt => range.0 = range.0.max(number + 1),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The promise `condition` over inputs meeting `needs`, as a contract.
    fn promise(inputs: &str, needs: &[&str], condition: &str, suffix: &str) -> Contract {
        let needs: String = needs
            .iter()
            .map(|need| format!("  need {need}\n"))
            .collect();
        let source = format!("promise p({inputs}){suffix}\n{needs}  {condition}\n");
        axiom_parser::parse(&axiom_parser::promise_file(&source).unwrap().rules).unwrap()
    }

    fn decide(inputs: &str, needs: &[&str], condition: &str, suffix: &str) -> Outcome {
        check(&promise(inputs, needs, condition, suffix), 10_000).unwrap()
    }

    #[test]
    fn a_promise_holds_only_when_proven() {
        let fee = |days: &str| format!("(m * min({days}, 30) * 5 / 10000)");
        let needs = ["m <= 10000000", "b <= 365", "a <= b"];
        let holds = format!("{} <= {}", fee("a"), fee("b"));
        assert_eq!(decide("m, a, b", &needs, &holds, ""), Outcome::Holds);
        let broken = format!("{} >= {}", fee("a"), fee("b"));
        let Outcome::Broken(inputs) = decide("m, a, b", &needs, &broken, "") else {
            panic!("a later day costs more");
        };
        let [m, a, b] = inputs[..] else {
            panic!("three inputs: {inputs:?}");
        };
        let fee = |days: u64| m * days.min(30) * 5 / 10000;
        assert!(a <= b && fee(a) < fee(b), "{inputs:?}");
    }

    #[test]
    fn one_broken_input_among_billions_is_not_missed() {
        // The search cannot hit x * 7 + 3 = 3000000006 by chance; Z3 must.
        let needs = ["x <= 600000000"];
        let outcome = decide("x", &needs, "x * 7 + 3 is not 3000000006", "");
        assert_eq!(outcome, Outcome::Broken(vec![428_571_429]));
        let outcome = decide("x", &needs, "x * 7 + 3 is not 3000000005", "");
        assert_eq!(outcome, Outcome::Holds);
    }

    #[test]
    fn no_accepted_input_is_not_a_kept_promise() {
        let contract = promise("a, b", &["a <= 10", "b <= 10"], "a <= 10", "");
        let needs = ["a <= 10", "b <= 10", "a * 2 > b + 20"];
        let empty = promise("a, b", &needs, "a <= 10", "");
        assert_eq!(check(&empty, 10_000).unwrap(), Outcome::NoInput);
        assert_eq!(check(&contract, 10_000).unwrap(), Outcome::Holds);
    }

    #[test]
    fn negative_and_big_numbers_are_searched_at_their_own_width() {
        let needs = ["a >= -100", "a <= 100"];
        let outcome = decide("a", &needs, "a > -7", " can be negative");
        assert_eq!(outcome, Outcome::Broken(vec![u64::from(-7i32 as u32)]));
        assert_eq!(
            decide("a", &needs, "a * a >= 0", " can be negative"),
            Outcome::Holds
        );
        let needs = ["a <= 1000000000000"];
        let outcome = decide("a", &needs, "a < 5000000000", " with big numbers");
        assert_eq!(outcome, Outcome::Broken(vec![5_000_000_000]));
    }

    #[test]
    fn an_undecided_promise_does_not_hold() {
        // True, as one factor of the number is above 4000000000, but to prove
        // it is to factor the number.
        let needs = ["a >= 2", "b >= 2", "a <= 4000000000", "b <= 4000000000"];
        let contract = promise(
            "a, b",
            &needs,
            "a * b is not 4294967321064771037",
            " with big numbers",
        );
        let outcome = check(&contract, 100).unwrap();
        assert!(matches!(outcome, Outcome::Unknown(_)), "{outcome:?}");
    }

    #[test]
    fn a_run_repeats_exactly() {
        let find = || decide("a, b", &["a <= 9999", "b <= 9999"], "a * b < 777777", "");
        assert!(matches!(find(), Outcome::Broken(_)));
        assert_eq!(find(), find());
    }
}
