//! Decides whether a claim about the code holds for every input it accepts.

use std::collections::BTreeMap;

use axiom_verify::promise::{self, Outcome, Parts};

use crate::emit;
use crate::graph::{Cmp, Graph, Id, Mark, Need, Node, Obligation, Op, Site};
use crate::hunt::Hunt;
use crate::ranges::Ranges;

/// How many values a search may compute: counted, not timed, so that it finds
/// the same input on every machine. The long one is for claims the proof does
/// not settle, and grows with the work the proof was given.
const QUICK_HUNT: usize = 20_000_000;
const LONG_HUNT_PER_MS: usize = 30_000;

#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    /// Proven for every input the code accepts.
    Holds,
    /// The claim is false for this input. The caller runs the code to confirm it.
    Broken(Vec<i64>),
    /// For this input the language does not compute the code exactly, so no
    /// proof about it would be true.
    Inexact {
        need: Need,
        site: Site,
        inputs: Vec<i64>,
    },
    /// Proven: the code accepts no input.
    NoInput,
    /// Neither proven nor broken, where if it is about one operation, and why.
    Unknown(Option<Site>, String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    pub answer: Answer,
    /// Inputs the code does not refuse when they are not whole numbers, or
    /// when they are past the limit: the answer does not cover those.
    pub fractions: Vec<usize>,
    pub unbounded: Vec<usize>,
}

/// Decides a claim about the part `mark` of the graph. `leaves` are the places
/// where the claim ends, each with the conditions under which it ends there and
/// its truth there. Each proof may take about `work_ms` milliseconds of work.
pub fn decide(
    graph: &mut Graph,
    mark: Mark,
    leaves: &[(Vec<Id>, Id)],
    work_ms: u32,
) -> Result<Decision, String> {
    let mut decision = Decision {
        answer: Answer::NoInput,
        fractions: Vec::new(),
        unbounded: Vec::new(),
    };
    let yes = graph.truth(true);
    let leaves: Vec<_> = leaves
        .iter()
        // A leaf that is simply true needs nothing of any input.
        .filter(|(_, claim)| *claim != yes)
        .collect();
    uncovered(graph, mark, &leaves, &mut decision);
    if let Some(answer) = inexact(graph, mark, work_ms)? {
        decision.answer = answer;
        return Ok(decision);
    }
    if leaves.is_empty() {
        // Still, the claim is about nothing if the code accepts nothing.
        let accepts = graph.accepts(mark);
        decision.answer = match check(graph, &[], &[accepts], yes, work_ms)? {
            Outcome::Unknown(reason) => Answer::Unknown(None, reason),
            Outcome::NoInput => Answer::NoInput,
            _ => Answer::Holds,
        };
        return Ok(decision);
    }
    for (path, claim) in leaves {
        let facts = facts(graph, path, mark.first..mark.end);
        match check(graph, &facts, &facts, *claim, work_ms)? {
            Outcome::Holds => {
                if decision.answer == Answer::NoInput {
                    decision.answer = Answer::Holds;
                }
            }
            Outcome::NoInput => {}
            Outcome::Broken(example) => {
                decision.answer = Answer::Broken(inputs(graph, &example.inputs));
                return Ok(decision);
            }
            // A later leaf may still be broken, which says more.
            Outcome::Unknown(reason) => decision.answer = Answer::Unknown(None, reason),
        }
    }
    Ok(decision)
}

/// How two versions of a function differ.
#[derive(Debug, Clone, PartialEq)]
pub struct Comparison {
    /// Inputs for which they may differ: one for each way found. The caller
    /// runs both to confirm it.
    pub inputs: Vec<Vec<i64>>,
    /// Why they are not proven to be the same, if no input is found.
    pub unclear: Option<String>,
}

/// Compares two parts of a graph: which inputs each accepts, and the values
/// `same` says are equal.
pub fn compare(
    graph: &mut Graph,
    old: Mark,
    new: Mark,
    same: Id,
    work_ms: u32,
) -> Result<Comparison, String> {
    let before = facts(graph, &[], old.first..old.end);
    let after = facts(graph, &[], new.first..new.end);
    let (kept, asked) = (graph.accepts(new), graph.accepts(old));
    let both: Vec<Id> = before.iter().chain(&after).copied().collect();
    let mut comparison = Comparison {
        inputs: Vec::new(),
        unclear: None,
    };
    for (facts, claim) in [(&before, kept), (&after, asked), (&both, same)] {
        if graph.nodes[claim] == Node::Bool(true) {
            continue;
        }
        match check(graph, facts, facts, claim, work_ms)? {
            Outcome::Holds | Outcome::NoInput => {}
            Outcome::Broken(example) => {
                comparison.inputs.push(inputs(graph, &example.inputs));
            }
            Outcome::Unknown(reason) => comparison.unclear = Some(reason),
        }
    }
    for part in [old, new] {
        match inexact(graph, part, work_ms)? {
            None => {}
            Some(Answer::Unknown(_, reason)) => comparison.unclear = Some(reason),
            Some(_) => {
                comparison.unclear = Some("its numbers can get too large to count exactly".into());
            }
        }
    }
    Ok(comparison)
}

/// What is known where `path` holds and the refusals `seen` have been passed.
/// Functions check the same inputs over and over, so what is known already is
/// left out.
fn facts(graph: &mut Graph, path: &[Id], seen: std::ops::Range<usize>) -> Vec<Id> {
    let mut known = Vec::new();
    for condition in path {
        parts(graph, *condition, &mut known);
    }
    let mut guarded: Vec<(Vec<Id>, Vec<Id>)> = Vec::new();
    for refusal in &graph.refusals[seen] {
        let rest: Vec<Id> = (refusal.path.iter())
            .filter(|condition| !path.contains(condition))
            .copied()
            .collect();
        if rest.is_empty() {
            parts(graph, refusal.accepts, &mut known);
        } else {
            let mut accepts = Vec::new();
            parts(graph, refusal.accepts, &mut accepts);
            guarded.push((rest, accepts));
        }
    }
    let mut facts = known.clone();
    for (rest, accepts) in guarded {
        for fact in accepts {
            if !known.contains(&fact) {
                let fact = graph.under(&rest, fact);
                parts(graph, fact, &mut facts);
            }
        }
    }
    facts
}

/// Adds the conditions `all` is made of that `out` does not have.
fn parts(graph: &Graph, all: Id, out: &mut Vec<Id>) {
    match graph.nodes[all] {
        Node::Bool(true) => {}
        Node::And(left, right) => {
            parts(graph, left, out);
            parts(graph, right, out);
        }
        _ if out.contains(&all) => {}
        _ => out.push(all),
    }
}

/// The limits that refusals put directly on an input, where `path` holds.
///
/// These hold even before the code reaches them. An input outside them is
/// refused there, or was refused earlier, whatever was computed in between:
/// the check reads the input itself. That goes for `input + 1 <= 300` too, as
/// adding a number keeps the order of numbers even where it rounds.
fn direct(graph: &Graph, path: &[Id], refusals: std::ops::Range<usize>) -> Vec<Id> {
    let mut found = Vec::new();
    for refusal in &graph.refusals[refusals] {
        if !refusal.path.iter().all(|part| path.contains(part)) {
            continue;
        }
        let mut rest = vec![refusal.accepts];
        while let Some(id) = rest.pop() {
            match graph.nodes[id] {
                Node::And(left, right) => rest.extend([left, right]),
                Node::Compare(cmp, left, right) if cmp != Cmp::Ne => {
                    let Node::Num(number) = graph.nodes[right] else {
                        continue;
                    };
                    let moved = match graph.nodes[left] {
                        Node::Input(_) => 0,
                        Node::Arith(Op::Add | Op::Sub, input, by) => {
                            match (graph.nodes[input], graph.nodes[by]) {
                                (Node::Input(_), Node::Num(by)) => by,
                                _ => continue,
                            }
                        }
                        _ => continue,
                    };
                    if i128::from(number).abs() + i128::from(moved).abs() < graph.limit.into() {
                        found.push(id);
                    }
                }
                _ => {}
            }
        }
    }
    found
}

/// Names the inputs the code leaves open at a place where the claim ends.
fn uncovered(graph: &Graph, mark: Mark, leaves: &[&(Vec<Id>, Id)], decision: &mut Decision) {
    let limit = i128::from(graph.limit);
    for (index, (_, condition)) in graph.inputs.iter().enumerate() {
        if *condition {
            continue;
        }
        let Some(id) = graph.nodes.iter().position(|n| *n == Node::Input(index)) else {
            continue;
        };
        for (path, _) in leaves {
            let whole = graph.whole[mark.whole.0..mark.whole.1]
                .iter()
                .any(|(at, input)| *input == index && at.iter().all(|part| path.contains(part)));
            if !whole && !decision.fractions.contains(&index) {
                decision.fractions.push(index);
            }
            let mut known = direct(graph, path, mark.first..mark.end);
            known.extend(path.iter().copied());
            let (low, high) = Ranges::new(graph, &known).of(id);
            if (low <= -limit || high >= limit) && !decision.unbounded.contains(&index) {
                decision.unbounded.push(index);
            }
        }
    }
}

/// An input for which some operation of the part is not exact, or why that
/// cannot be told. `None` when every operation is proven exact.
///
/// Each need may count on the needs before it: where the first inexact
/// operation happens, everything before it was exact.
fn inexact(graph: &mut Graph, mark: Mark, work_ms: u32) -> Result<Option<Answer>, String> {
    // Needs with the same facts are asked together.
    let mut groups: BTreeMap<(Vec<Id>, usize), Vec<Obligation>> = BTreeMap::new();
    for obligation in &graph.obligations {
        if obligation.first == mark.first {
            groups
                .entry((obligation.path.clone(), obligation.seen))
                .or_default()
                .push(obligation.clone());
        }
    }
    let mut unknown = None;
    // Where each need was proven. It is met also where more is known.
    let mut proven: Vec<(Need, Vec<Id>, usize)> = Vec::new();
    for ((path, seen), obligations) in groups {
        let no = graph.truth(false);
        if path.contains(&no) {
            continue;
        }
        let mut known = facts(graph, &path, mark.first..seen);
        for fact in direct(graph, &path, seen..mark.end) {
            parts(graph, fact, &mut known);
        }
        let mut ranges = Ranges::new(graph, &known);
        let left: Vec<_> = obligations
            .into_iter()
            .filter(|obligation| !ranges.meet(obligation.need))
            .filter(|obligation| {
                !proven.iter().any(|(need, at, after)| {
                    *need == obligation.need
                        && *after <= seen
                        && at.iter().all(|part| path.contains(part))
                })
            })
            .collect();
        if left.is_empty() {
            continue;
        }
        let met: Vec<Id> = left.iter().map(|one| met(graph, one.need)).collect();
        let yes = graph.truth(true);
        let all = met.iter().fold(yes, |all, one| graph.and(all, *one));
        match check(graph, &known, &known, all, work_ms)? {
            Outcome::Holds | Outcome::NoInput => {
                proven.extend(left.iter().map(|one| (one.need, path.clone(), seen)));
            }
            Outcome::Broken(example) => {
                let inputs = inputs(graph, &example.inputs);
                let first = met
                    .iter()
                    .position(|one| graph.evaluate(*one, &inputs) != Some(1))
                    .unwrap_or(0);
                return Ok(Some(Answer::Inexact {
                    need: left[first].need,
                    site: left[first].site,
                    inputs,
                }));
            }
            Outcome::Unknown(reason) => {
                unknown.get_or_insert(Answer::Unknown(Some(left[0].site), reason));
            }
        }
    }
    Ok(unknown)
}

/// `need` as a condition on the values it is about. It is true exactly when
/// the need is met, also where the operation itself would not fit in 64 bits.
fn met(graph: &mut Graph, need: Need) -> Id {
    let (zero, one) = (graph.number(0), graph.number(1));
    let limit = graph.limit;
    match need {
        Need::NotNegative(value) => graph.compare(Cmp::Ge, value, zero),
        Need::Positive(value) => graph.compare(Cmp::Ge, value, one),
        Need::NotZero(value) => graph.compare(Cmp::Ne, value, zero),
        // Two numbers within the limit add up to one that fits in 64 bits.
        Need::Within(op @ (Op::Add | Op::Sub), left, right) => {
            let value = graph.raw(op, left, right);
            let (least, most) = (graph.number(-limit), graph.number(limit));
            let (low, high) = (
                graph.compare(Cmp::Ge, value, least),
                graph.compare(Cmp::Le, value, most),
            );
            graph.and(low, high)
        }
        // |left| * |right| <= limit, asked by division: the product may not fit.
        Need::Within(_, left, right) => {
            let (left, right) = (size(graph, left), size(graph, right));
            let most = graph.number(limit);
            let share = graph.raw(Op::Div, most, right);
            let fits = graph.compare(Cmp::Le, left, share);
            let none = graph.compare(Cmp::Eq, right, zero);
            let yes = graph.truth(true);
            graph.choose(none, yes, fits)
        }
    }
}

/// The value without its sign.
fn size(graph: &mut Graph, value: Id) -> Id {
    let zero = graph.number(0);
    if let Node::Num(number) = graph.nodes[value] {
        return graph.number(number.abs());
    }
    let negative = graph.compare(Cmp::Lt, value, zero);
    let turned = graph.raw(Op::Sub, zero, value);
    graph.choose(negative, turned, value)
}

/// Asks whether `claim` holds wherever `facts` do. `bounds` are the facts that
/// say how large each input can be.
fn check(
    graph: &Graph,
    bounds: &[Id],
    facts: &[Id],
    claim: Id,
    work_ms: u32,
) -> Result<Outcome, String> {
    let mut ranges = Ranges::new(graph, bounds);
    let mut limits = vec![(0, 1); graph.inputs.len()];
    for (id, node) in graph.nodes.iter().enumerate() {
        if let Node::Input(index) = node
            && !graph.inputs[*index].1
        {
            limits[*index] = ranges.of(id);
        }
    }
    let broken = |inputs: Vec<i64>| {
        Outcome::Broken(promise::Example {
            inputs: inputs.into_iter().map(|input| input as u64).collect(),
            lists: Vec::new(),
        })
    };
    let mut hunt = Hunt::new(graph, &limits, facts, claim);
    if let Some(inputs) = hunt.run(QUICK_HUNT, false) {
        return Ok(broken(inputs));
    }
    let contract = emit::contract(graph, &limits, facts, claim)?;
    let outcome = promise::check(&contract, &Parts::default(), work_ms)?;
    Ok(match outcome {
        Outcome::Unknown(_) => hunt
            .run(LONG_HUNT_PER_MS.saturating_mul(work_ms as usize), true)
            .map_or(outcome, broken),
        _ => outcome,
    })
}

/// The inputs of the graph among those of the contract, as signed numbers.
fn inputs(graph: &Graph, words: &[u64]) -> Vec<i64> {
    words[..graph.inputs.len()]
        .iter()
        .map(|word| *word as i64)
        .collect()
}
