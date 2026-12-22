//! Compares two versions of a rule: which inputs only one of them accepts,
//! and whether both give the same answer for every input both accept.
//!
//! The question is about answers alone. It does not prove a rule's `promise`
//! lines; building the rule does.

use std::time::{Duration, Instant};

use axiom_parser::{Contract, DeclarationKind, Type};
use z3::{
    Params, SatResult, Solver,
    ast::{BV, Bool},
};

use crate::{
    bits, constrain_bool_parameters, contract_inputs, int_check, model_inputs,
    preconditions_to_bool, symbolic,
};

/// Whether an input with some property exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found<T> {
    /// Proven: there is none.
    Never,
    /// One such input.
    At(T),
    /// Z3 could not tell, and why.
    Unknown(String),
}

/// An input both versions accept, and the two answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub inputs: Vec<u64>,
    pub old: u64,
    pub new: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comparison {
    /// An input the old rule accepts and the new one refuses.
    pub refused: Found<Vec<u64>>,
    /// An input the new rule accepts and the old one refuses.
    pub accepted: Found<Vec<u64>>,
    /// An input both accept, with different answers.
    pub changed: Found<Change>,
    /// Some input is accepted by both. When this is `Never`, so is `changed`,
    /// and the answers were never compared.
    pub shared: Found<Vec<u64>>,
}

impl Comparison {
    /// Proven to accept the same inputs and answer the same for each.
    pub fn is_same(&self) -> bool {
        self.refused == Found::Never
            && self.accepted == Found::Never
            && self.changed == Found::Never
            && matches!(self.shared, Found::At(_))
    }
}

/// Why [`compare`] cannot take these two versions, or `None` when it can.
/// Inputs are matched by place, as callers pass them.
pub fn incomparable(old: &Contract, new: &Contract) -> Option<String> {
    for contract in [old, new] {
        if contract.list.is_some() {
            return Some("rules over lists of any length are not supported yet".into());
        }
        if contract.repeat.is_some() {
            return Some(
                "rules that repeat a step or call themselves are not supported yet".into(),
            );
        }
        let scalar = |ty: &Type| matches!(ty, Type::U32 | Type::I32 | Type::Bool);
        if contract.kind != DeclarationKind::Contract
            || contract.result_value().is_none()
            || !scalar(&contract.return_type)
            || !contract.params.iter().all(|param| scalar(&param.ty))
        {
            return Some("this kind of rule is not supported yet".into());
        }
    }
    if old.params.len() != new.params.len() {
        let count = |n: usize| format!("{n} input{}", if n == 1 { "" } else { "s" });
        return Some(format!(
            "it took {} and now takes {}",
            count(old.params.len()),
            count(new.params.len())
        ));
    }
    if old.wide != new.wide {
        return Some("only one version is `with big numbers`".into());
    }
    if old.decimals != new.decimals {
        return Some(format!(
            "it had {} decimal places and now has {}",
            old.decimals, new.decimals
        ));
    }
    if old.return_type != new.return_type
        || old
            .params
            .iter()
            .map(|p| &p.ty)
            .ne(new.params.iter().map(|p| &p.ty))
    {
        return Some("only one version is `can be negative`".into());
    }
    for (before, after) in old.params.iter().zip(&new.params) {
        let values = |contract: &Contract, name: &str| {
            contract.choice_of(name).map(|choice| choice.values.clone())
        };
        if values(old, &before.name) != values(new, &after.name) {
            return Some(format!("the values input {} can take changed", after.name));
        }
    }
    if answer_names(old).is_some() != answer_names(new).is_some() {
        return Some("only one version answers with a name or text".into());
    }
    None
}

/// The names a rule's answers stand for: answer `n` is the `n`th name.
fn answer_names(contract: &Contract) -> Option<Vec<&str>> {
    if let Some(choice) = &contract.answer_choice {
        let names = choice.values.iter();
        return Some(names.map(|name| axiom_parser::value_text(name)).collect());
    }
    let labels = &contract.labels;
    (!labels.is_empty()).then(|| labels.iter().map(String::as_str).collect())
}

/// Answers with a name whose number changed: the name, its old number and its
/// new one. The answer reads the same, but generated library code returns the
/// number, so its callers see a change that [`compare`] does not.
pub fn renumbered_answers(old: &Contract, new: &Contract) -> Vec<(String, usize, usize)> {
    let (Some(before), Some(after)) = (answer_names(old), answer_names(new)) else {
        return Vec::new();
    };
    after
        .iter()
        .enumerate()
        .filter_map(|(at, name)| {
            let was = before.iter().position(|old| old == name)?;
            (was != at).then(|| (name.to_string(), was, at))
        })
        .collect()
}

/// Choice types the rule uses under another name than before, as (old, new).
/// Generated code names its constants after the type (`Size.small`).
pub fn renamed_types(old: &Contract, new: &Contract) -> Vec<(String, String)> {
    let inputs = old
        .params
        .iter()
        .zip(&new.params)
        .map(|(before, after)| (old.choice_of(&before.name), new.choice_of(&after.name)));
    let answers = (old.answer_choice.as_ref(), new.answer_choice.as_ref());
    let mut renamed = Vec::new();
    for pair in inputs.chain([answers]) {
        if let (Some(before), Some(after)) = pair
            && before.name != after.name
        {
            renamed.push((before.name.clone(), after.name.clone()));
        }
    }
    renamed.sort();
    renamed.dedup();
    renamed
}

/// Compares two versions of a rule within `timeout_ms` of solver time. The
/// caller has checked that they are not [`incomparable`].
pub fn compare(old: &Contract, new: &Contract, timeout_ms: u32) -> Result<Comparison, String> {
    if let Some(reason) = incomparable(old, new) {
        return Err(reason);
    }
    let _width = crate::Width::of(old);
    // Fresh symbols: an input may have another name in the other version.
    let args: Vec<BV> = old
        .params
        .iter()
        .map(|_| BV::fresh_const("input", bits()))
        .collect();
    let search = Search {
        rule: old,
        args: &args,
        deadline: Instant::now() + Duration::from_millis(u64::from(timeout_ms)),
    };
    let before = search.version(old)?;
    let after = search.version(new)?;

    let shared = search.find(&[&before.accepts, &after.accepts]);
    let changed = match (&shared, answer_names(old), answer_names(new)) {
        (Found::Never, ..) => Found::Never,
        (_, Some(old_names), Some(new_names)) if old_names != new_names => {
            // The same name may have another place in the other version.
            let places: Vec<u64> = new_names
                .iter()
                .enumerate()
                .map(|(at, name)| {
                    let known = old_names.iter().position(|old| old == name);
                    known.unwrap_or(old_names.len() + at) as u64
                })
                .collect();
            let renamed =
                places
                    .iter()
                    .enumerate()
                    .fold(after.answer.clone(), |rest, (at, place)| {
                        let here = after.answer.eq(BV::from_u64(at as u64, bits()));
                        here.ite(&BV::from_u64(*place, bits()), &rest)
                    });
            search.change(&before, &after, &before.answer.ne(&renamed))
        }
        _ => search.change(&before, &after, &before.answer.ne(&after.answer)),
    };
    Ok(Comparison {
        refused: search.find(&[&before.accepts, &after.accepts.not()]),
        accepted: search.find(&[&after.accepts, &before.accepts.not()]),
        changed,
        shared,
    })
}

/// One version of the rule, over the shared inputs.
struct Version {
    accepts: Bool,
    answer: BV,
}

struct Search<'a> {
    rule: &'a Contract,
    args: &'a [BV],
    deadline: Instant,
}

impl Search<'_> {
    /// `contract` over the shared inputs. An error when its `need` lines or
    /// its answer can divide by zero, since then it has no answer to compare.
    fn version(&self, contract: &Contract) -> Result<Version, String> {
        let unused = BV::fresh_const("result", bits());
        let inputs = contract_inputs(contract, self.args, &unused);
        let accepts = preconditions_to_bool(contract, self.args, &unused)?;
        let mut undefined = Vec::new();
        for clause in &contract.requires {
            undefined.push(symbolic::definedness(clause, &inputs, None)?.not());
        }
        let value = contract
            .result_value()
            .ok_or("a rule without a written answer cannot be compared")?;
        let answer = symbolic::value(value, &inputs, Some(&contract.return_type))?;
        undefined.push(Bool::and(&[&accepts, &answer.defined.not()]));
        match self.find(&[&Bool::or(&undefined)]) {
            Found::Never => {}
            Found::At(_) => {
                return Err("it can divide by zero; run `tenet check` on it first".into());
            }
            Found::Unknown(reason) => {
                return Err(format!("cannot tell whether it divides by zero: {reason}"));
            }
        }
        Ok(Version {
            accepts,
            answer: symbolic::as_word(&answer.value)?,
        })
    }

    fn change(&self, before: &Version, after: &Version, differ: &Bool) -> Found<Change> {
        let facts = [&before.accepts, &after.accepts, differ];
        self.find_reading(&facts, |solver| {
            let answers = model_inputs(solver, &[before.answer.clone(), after.answer.clone()])?;
            Ok(Change {
                inputs: model_inputs(solver, self.args)?,
                old: answers[0],
                new: answers[1],
            })
        })
    }

    fn find(&self, facts: &[&Bool]) -> Found<Vec<u64>> {
        self.find_reading(facts, |solver| model_inputs(solver, self.args))
    }

    /// An input for which every fact holds, read from the model by `read`.
    fn find_reading<T>(
        &self,
        facts: &[&Bool],
        read: impl Fn(&Solver) -> Result<T, String>,
    ) -> Found<T> {
        let solver = self.solver(facts);
        if int_check::proves_unsat(&solver) {
            return Found::Never;
        }
        match self.check(&solver, self.deadline) {
            Ok(false) => return Found::Never,
            Ok(true) => {}
            Err(reason) => return Found::Unknown(reason),
        }
        let solver = self.nearest_zero(facts, solver);
        read(&solver).map_or_else(Found::Unknown, Found::At)
    }

    fn solver(&self, facts: &[&Bool]) -> Solver {
        let solver = Solver::new();
        constrain_bool_parameters(&solver, self.rule, self.args);
        for fact in facts {
            solver.assert(*fact);
        }
        solver
    }

    /// Whether the assertions can hold, or why Z3 cannot tell by `deadline`.
    fn check(&self, solver: &Solver, deadline: Instant) -> Result<bool, String> {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err("out of time".into());
        }
        let mut params = Params::new();
        params.set_u32("timeout", left.as_millis().max(1) as u32);
        solver.set_params(&params);
        match solver.check() {
            SatResult::Sat => Ok(true),
            SatResult::Unsat => Ok(false),
            SatResult::Unknown => Err(solver
                .get_reason_unknown()
                .unwrap_or_else(|| "solver unknown".into())),
        }
    }

    /// Moves each input in turn as near to 0 as the facts allow, so the input
    /// shown sits on the boundary that changed rather than anywhere past it.
    /// This only picks a better example: it stops after a short time, and any
    /// model it returns meets every fact.
    fn nearest_zero(&self, facts: &[&Bool], found: Solver) -> Solver {
        const SHRINK: Duration = Duration::from_secs(2);
        let deadline = self.deadline.min(Instant::now() + SHRINK);
        let mut best = found;
        let mut limits: Vec<Bool> = Vec::new();
        for (arg, param) in self.args.iter().zip(&self.rule.params) {
            let signed = param.ty == Type::I32;
            let within = |limit: u64| {
                let limit = BV::from_u64(limit, bits());
                if signed {
                    Bool::and(&[&arg.bvsle(&limit), &arg.bvsge(limit.bvneg())])
                } else {
                    arg.bvule(&limit)
                }
            };
            let distance = |solver: &Solver| -> Option<u64> {
                let word = *model_inputs(solver, std::slice::from_ref(arg))
                    .ok()?
                    .first()?;
                Some(match (signed, bits()) {
                    (false, _) => word,
                    (true, 64) => (word as i64).unsigned_abs(),
                    (true, _) => u64::from((word as u32 as i32).unsigned_abs()),
                })
            };
            let (mut low, Some(mut high)) = (0, distance(&best)) else {
                return best;
            };
            while low < high {
                let middle = low + (high - low) / 2;
                let solver = self.solver(facts);
                for limit in &limits {
                    solver.assert(limit);
                }
                solver.assert(within(middle));
                match self.check(&solver, deadline) {
                    Ok(true) => {
                        high = distance(&solver).unwrap_or(middle).min(middle);
                        best = solver;
                    }
                    Ok(false) => low = middle + 1,
                    Err(_) => return best,
                }
            }
            limits.push(within(high));
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn versions(old: &str, new: &str) -> Comparison {
        let [old, new] = [old, new].map(|source| axiom_parser::parse(source).unwrap());
        compare(&old, &new, 10_000).unwrap()
    }

    fn reason(old: &str, new: &str) -> String {
        let [old, new] = [old, new].map(|source| axiom_parser::parse(source).unwrap());
        incomparable(&old, &new).expect("not comparable")
    }

    const FEE: &str =
        "fee(total)\n  need total <= 1000000\n  total >= 50000 -> 0\n  else -> 3000\n";

    #[test]
    fn a_rewritten_rule_is_proven_the_same() {
        let rewritten =
            "fee(amount)\n  need amount < 1000001\n  amount < 50000 -> 3000\n  else -> 0\n";
        assert!(versions(FEE, rewritten).is_same());
    }

    #[test]
    fn a_moved_boundary_is_shown_at_the_boundary() {
        let moved = FEE.replace(">= 50000", "> 50000");
        let result = versions(FEE, &moved);
        assert_eq!(result.refused, Found::Never);
        assert_eq!(result.accepted, Found::Never);
        let change = Change {
            inputs: vec![50000],
            old: 0,
            new: 3000,
        };
        assert_eq!(result.changed, Found::At(change));
    }

    #[test]
    fn a_changed_need_is_reported_apart_from_the_answers() {
        let wider = FEE.replace("1000000", "2000000");
        let result = versions(FEE, &wider);
        assert_eq!(result.refused, Found::Never);
        assert_eq!(result.accepted, Found::At(vec![1000001]));
        assert_eq!(result.changed, Found::Never);
        assert!(!result.is_same());
        assert_eq!(versions(&wider, FEE).refused, Found::At(vec![1000001]));
    }

    #[test]
    fn rules_with_no_input_in_common_are_not_the_same() {
        let low = "f(a)\n  need a <= 5\n  always -> a\n";
        let high = "f(a)\n  need a >= 6\n  need a <= 9\n  always -> a\n";
        let result = versions(low, high);
        assert_eq!(result.shared, Found::Never);
        assert!(!result.is_same());
    }

    #[test]
    fn signed_answers_and_inputs_are_compared_signed() {
        let head = "f(a) can be negative\n  need a >= -100 and a <= 100\n";
        let old = format!("{head}  a < -10 -> a / 2\n  else -> 0\n");
        let new = format!("{head}  a < -12 -> a / 2\n  else -> 0\n");
        let minus = |n: i32| u64::from(n as u32);
        let change = Change {
            inputs: vec![minus(-11)],
            old: minus(-5),
            new: 0,
        };
        assert_eq!(versions(&old, &new).changed, Found::At(change));
    }

    #[test]
    fn big_numbers_are_compared_as_64_bits() {
        let old = "f(a) with big numbers\n  need a <= 9000000000\n  always -> a\n";
        let new =
            "f(a) with big numbers\n  need a <= 9000000000\n  a > 8000000000 -> 0\n  else -> a\n";
        let change = Change {
            inputs: vec![8_000_000_001],
            old: 8_000_000_001,
            new: 0,
        };
        assert_eq!(versions(old, new).changed, Found::At(change));
    }

    #[test]
    fn inputs_are_matched_by_place_not_by_name() {
        let old = "f(a, b)\n  need a <= 9 and b <= 9\n  always -> a * 2 + b\n";
        let swapped = "f(b, a)\n  need a <= 9 and b <= 9\n  always -> a * 2 + b\n";
        assert!(matches!(versions(old, swapped).changed, Found::At(_)));
    }

    #[test]
    fn text_answers_are_compared_as_text() {
        let old = "f(a)\n  a > 5 -> \"high\"\n  else -> \"low\"\n";
        let reordered = "f(a)\n  a <= 5 -> \"low\"\n  else -> \"high\"\n";
        assert!(versions(old, reordered).is_same());
        let [first, second] = [old, reordered].map(|s| axiom_parser::parse(s).unwrap());
        assert_eq!(
            renumbered_answers(&first, &second),
            [("low".to_string(), 1, 0), ("high".to_string(), 0, 1)]
        );
        let renamed = "f(a)\n  a > 5 -> \"top\"\n  else -> \"low\"\n";
        let Found::At(change) = versions(old, renamed).changed else {
            panic!("a new text is a new answer");
        };
        assert_eq!(change.inputs, vec![6]);
    }

    #[test]
    fn no_time_is_never_the_same() {
        let [old, new] =
            [FEE, &FEE.replace("50000", "60000")].map(|s| axiom_parser::parse(s).unwrap());
        // Zero time may stop at any question, but none may be answered "same".
        assert!(!compare(&old, &new, 0).is_ok_and(|result| result.is_same()));
    }

    #[test]
    fn versions_with_other_number_forms_are_refused() {
        let plain = "f(a)\n  need a <= 9\n  always -> a\n";
        let with = |form: &str| format!("f(a) {form}\n  need a <= 9 and a >= 0\n  always -> a\n");
        assert!(reason(plain, &with("with big numbers")).contains("big numbers"));
        assert!(reason(plain, &with("with 2 decimals")).contains("decimal places"));
        assert!(reason(plain, &with("can be negative")).contains("negative"));
        let two = "f(a, b)\n  need a <= 9 and b <= 9\n  always -> a\n";
        assert!(reason(plain, two).contains("1 input and now takes 2 inputs"));
    }

    /// Every pair of these rules, against trying every input of both.
    #[test]
    fn every_verdict_agrees_with_trying_all_inputs() {
        use crate::reference::{Value, eval_spec};
        let rules = [
            "a <= 6 and b <= 6\n  a > b -> a - b\n  else -> b - a",
            "a <= 6 and b <= 6\n  always -> max(a, b) - min(a, b)",
            "a <= 6 and b <= 7\n  a >= b -> a - b\n  else -> b - a",
            "a <= 6 and b <= 6 and b >= 1\n  always -> a / b",
            "a <= 6 and b <= 6 and b >= 1\n  a < b -> 0\n  else -> (a - a mod b) / b",
            "a <= 6 and b <= 6\n  a is 3 and b is 5 -> 9\n  a > b -> a - b\n  else -> b - a",
            "a >= 7 and a <= 9 and b <= 6\n  always -> a - b",
        ]
        .map(|body| axiom_parser::parse(&format!("f(a, b)\n  need {body}\n")).unwrap());
        let accepts = |rule: &Contract, inputs: &[u32]| {
            rule.requires
                .iter()
                .all(|need| eval_spec(need, rule, inputs, 0) == Ok(Value::Bool(true)))
        };
        let answer = |rule: &Contract, inputs: &[u32]| {
            eval_spec(rule.result_value().unwrap(), rule, inputs, 0).unwrap()
        };
        let all: Vec<[u32; 2]> = (0..12).flat_map(|a| (0..12).map(move |b| [a, b])).collect();
        let any = |test: &dyn Fn(&[u32]) -> bool| all.iter().any(|inputs| test(inputs));
        let narrow = |inputs: &[u64]| inputs.iter().map(|v| *v as u32).collect::<Vec<_>>();
        for old in &rules {
            for new in &rules {
                let result = compare(old, new, 10_000).unwrap();
                let refused = any(&|i| accepts(old, i) && !accepts(new, i));
                let accepted = any(&|i| accepts(new, i) && !accepts(old, i));
                let shared = any(&|i| accepts(old, i) && accepts(new, i));
                let changed = any(&|i| {
                    accepts(old, i) && accepts(new, i) && answer(old, i) != answer(new, i)
                });
                assert_eq!(matches!(result.refused, Found::At(_)), refused);
                assert_eq!(matches!(result.accepted, Found::At(_)), accepted);
                assert_eq!(matches!(result.shared, Found::At(_)), shared);
                assert_eq!(matches!(result.changed, Found::At(_)), changed);
                assert_eq!(
                    result.is_same(),
                    shared && !refused && !accepted && !changed
                );
                if let Found::At(change) = result.changed {
                    let inputs = narrow(&change.inputs);
                    assert!(accepts(old, &inputs) && accepts(new, &inputs));
                    assert_eq!(answer(old, &inputs), Value::U32(change.old as u32));
                    assert_eq!(answer(new, &inputs), Value::U32(change.new as u32));
                }
            }
        }
    }
}
