//! Decides a promise: a condition that must hold for every input a contract
//! accepts. The contract answers 1 where the condition holds and 0 elsewhere.
//!
//! A broken promise is mostly broken for many inputs, and trying inputs finds
//! one in milliseconds where Z3 may take minutes. A search can only miss: a
//! promise holds when Z3 proves it, never because no input was found.

use std::cell::Cell;

use axiom_ami::Expr;
use axiom_parser::{BinaryOp, Contract, Fold, ListRule, SpecExpr, Type, typed};
use z3::{
    SatResult, Solver,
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
    Broken(Example),
    /// Proven: no input is accepted, so nothing was promised.
    NoInput,
    /// Neither proven nor broken, and why.
    Unknown(String),
}

/// An input, as the rules really answer for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Example {
    /// A value for each input of the contract.
    pub inputs: Vec<u64>,
    /// For a promise over lists of any length: the items of each list.
    pub lists: Vec<Vec<u64>>,
}

/// What stands behind the inputs of a promise's contract that are not the
/// promise's own.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Parts {
    /// The item rules of a promise over lists of any length, in the order of
    /// `ListRule::items`. Each needs what the rules it calls need.
    pub items: Vec<Contract>,
    /// The rules that repeat, each called before the ones whose inputs it
    /// gives. Their hidden inputs are the last ones of the contract.
    pub repeats: Vec<Repeated>,
    /// What is true of the hidden inputs, for every input of the promise.
    pub facts: Vec<SpecExpr>,
    /// Also true of them: how each step computes its answer. Apart, as many
    /// promises follow without it, and with it are harder to prove.
    pub steps: Vec<SpecExpr>,
    /// True of the totals of the lists if the first, a promise about one item
    /// of each, holds. Tried only when the promise is not proven without them.
    pub lemmas: Vec<(Contract, SpecExpr)>,
}

/// A call of a rule that repeats a step (or calls itself). The contract has
/// two hidden inputs for it: its answer, and the answer one step earlier.
#[derive(Debug, Clone, PartialEq)]
pub struct Repeated {
    pub start: Contract,
    /// Its `repeat` is set.
    pub step: Contract,
    /// Over the inputs of the contract.
    pub args: Vec<SpecExpr>,
}

/// How many inputs [`Repeated`] adds to the contract.
pub const HIDDEN: usize = 2;

/// What the search may spend, counted in expression nodes and not in time, so
/// that it finds the same input on every machine. Most inputs reach only a few
/// nodes, as they are refused or take one branch.
const SEARCH_NODES: usize = 4_000_000_000;
const SEARCH_TRIES: usize = 2_000_000;
/// The same for steps and items, which run in full for every input.
const LOOP_NODES: usize = 300_000_000;
/// The search tries no input that takes more steps, and no longer list.
const MOST_STEPS: u64 = 10_000;
const MOST_ITEMS: u64 = 50;
/// The integer proof gets this share of the time; it decides nearly every
/// promise that holds.
const INT_SHARE: u32 = 2;

/// Decides the promise `contract` states, within about `work_ms` milliseconds of
/// work for each proof.
///
/// On a thread of its own, so in a Z3 context of its own: what Z3 proved
/// before in a context changes how long the next proof takes, and a promise
/// would be proven or not depending on which ones were checked before it.
pub fn check(contract: &Contract, parts: &Parts, work_ms: u32) -> Result<Outcome, String> {
    std::thread::scope(|scope| {
        scope
            .spawn(|| check_here(contract, parts, work_ms))
            .join()
            .map_err(|_| "the check stopped unexpectedly".to_string())?
    })
}

fn check_here(contract: &Contract, parts: &Parts, work_ms: u32) -> Result<Outcome, String> {
    let _width = Width::of(contract);
    let mut search = Search::new(contract, parts)?;
    // A short search first: it finds nearly every broken promise. The long
    // one is only for promises the integer proof does not settle.
    if let Some(example) = search.run(search.tries / 10)? {
        return Ok(Outcome::Broken(example));
    }
    // The proof reads the hidden inputs as any numbers the facts allow.
    let mut contract = contract.clone();
    contract.requires.extend(parts.facts.iter().cloned());
    let light = contract.clone();
    contract.requires.extend(parts.steps.iter().cloned());
    let mut contract = &contract;
    let args: Vec<BV> = contract
        .params
        .iter()
        .map(|_| BV::fresh_const("input", bits()))
        .collect();
    let unused = BV::fresh_const("result", bits());
    let accepts = preconditions_to_bool(contract, &args, &unused)?;
    if !search.accepted_any {
        match find(contract, &args, &[&accepts], work_ms)? {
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
    let holds = (!parts.steps.is_empty() && {
        let accepts = preconditions_to_bool(&light, &args, &unused)?;
        proves_none(contract, &args, &[&accepts, &broken], work_ms / 4)
    }) || proves_none(contract, &args, &[&accepts, &broken], work_ms);
    let mut learned = contract.clone();
    let mut accepts = accepts;
    let mut holds = holds;
    if !holds {
        for (item, fact) in &parts.lemmas {
            if check_here(item, &Parts::default(), work_ms / 10)? == Outcome::Holds {
                search.facts.push(lowered(contract, fact)?);
                learned.requires.push(fact.clone());
            }
        }
        if learned.requires.len() > contract.requires.len() {
            contract = &learned;
            accepts = preconditions_to_bool(contract, &args, &unused)?;
            holds = proves_none(contract, &args, &[&accepts, &broken], work_ms);
        }
    }
    // Z3's word that some input is accepted is about the facts, which may
    // allow what no list and no repeated step gives.
    if holds && (search.accepted_any || search.exact()) {
        return Ok(Outcome::Holds);
    }
    if let Some(example) = search.run(search.tries)? {
        return Ok(Outcome::Broken(example));
    }
    if !search.accepted_any && !search.exact() {
        return Ok(Outcome::Unknown(
            "found no input that every rule accepts".to_string(),
        ));
    }
    if holds {
        return Ok(Outcome::Holds);
    }
    Ok(
        match find(contract, &args, &[&accepts, &broken], work_ms)? {
            Found::None => Outcome::Holds,
            Found::At(inputs) => match search.confirm(inputs)? {
                Some(example) => Outcome::Broken(example),
                None => Outcome::Unknown(if search.list.is_some() {
                    "it does not follow from the totals of the lists, and the proof knows nothing else about their items".to_string()
                } else {
                    one_step(parts)
                }),
            },
            Found::Unknown(_) if !parts.repeats.is_empty() => Outcome::Unknown(one_step(parts)),
            Found::Unknown(reason) => Outcome::Unknown(reason),
        },
    )
}

/// Why a promise about rules that repeat may not be proven.
fn one_step(parts: &Parts) -> String {
    let mut names: Vec<&str> = (parts.repeats.iter())
        .filter_map(|call| Some(call.step.repeat.as_ref()?.name.as_str()))
        .collect();
    names.dedup();
    format!(
        "of `{}` the proof knows the rule's own `promise` lines and one step: compare `n` with `n + 1` steps, not with any other number, or add a `promise` line to the rule",
        names.join("`, `")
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

fn proves_none(contract: &Contract, args: &[BV], facts: &[&Bool], work_ms: u32) -> bool {
    int_check::proves_unsat_within(&solver(contract, args, facts), work_ms / INT_SHARE)
}

/// An input for which every fact holds.
fn find(contract: &Contract, args: &[BV], facts: &[&Bool], work_ms: u32) -> Result<Found, String> {
    let solver = solver(contract, args, facts);
    crate::work::limit(&solver, work_ms);
    Ok(match solver.check() {
        SatResult::Unsat => Found::None,
        SatResult::Sat => Found::At(model_inputs(&solver, args)?),
        SatResult::Unknown => Found::Unknown(crate::work::unknown(&solver)),
    })
}

/// A rule ready to run: what it needs, and its answer.
struct Code {
    requires: Vec<Expr>,
    answer: Expr,
    nodes: usize,
}

impl Code {
    fn of(contract: &Contract) -> Result<Self, String> {
        let requires = contract
            .requires
            .iter()
            .map(|clause| lowered(contract, clause))
            .collect::<Result<Vec<_>, _>>()?;
        let answer = lowered(contract, answer(contract)?)?;
        let nodes = requires.iter().chain([&answer]).map(node_count).sum();
        Ok(Self {
            requires,
            answer,
            nodes,
        })
    }

    fn accepts(&self, inputs: &[u64]) -> bool {
        self.requires
            .iter()
            .all(|clause| matches!(clause.try_eval_bits(inputs, bits()), Ok(1)))
    }

    /// The answer, for inputs the rule accepts.
    fn run(&self, inputs: &[u64]) -> Option<u64> {
        self.accepts(inputs)
            .then(|| self.answer.try_eval_bits(inputs, bits()).ok())?
    }
}

/// A [`Repeated`] ready to run.
struct Loop {
    start: Code,
    step: Code,
    args: Vec<Expr>,
    count: usize,
    counted: bool,
}

impl Loop {
    fn of(contract: &Contract, call: &Repeated) -> Result<Self, String> {
        let rule = call
            .step
            .repeat
            .as_ref()
            .ok_or_else(|| format!("{} does not repeat", call.step.name))?;
        Ok(Self {
            start: Code::of(&call.start)?,
            step: Code::of(&call.step)?,
            args: call
                .args
                .iter()
                .map(|arg| lowered(contract, arg))
                .collect::<Result<_, _>>()?,
            count: rule.count,
            counted: rule.counted,
        })
    }
}

/// What the search picks: the numbers and the lists the promise is given.
#[derive(Clone, PartialEq)]
struct Picked {
    numbers: Vec<i128>,
    lists: Vec<Vec<i128>>,
}

/// Tries inputs where rules change their answer: near the numbers written in
/// the contract, at the ends of each range, near another input, and at random.
struct Search {
    promise: Code,
    /// The limits of the numbers, then of the items of each list.
    ranges: Vec<(i128, i128)>,
    lists: Vec<(i128, i128)>,
    numbers: Vec<i128>,
    list: Option<ListRule>,
    items: Vec<Code>,
    loops: Vec<Loop>,
    facts: Vec<Expr>,
    signed: bool,
    /// How many nodes steps and items may still take.
    left: Cell<usize>,
    /// xorshift state: fixed, so a run repeats exactly.
    random: u64,
    tries: usize,
    accepted_any: bool,
}

impl Search {
    fn new(contract: &Contract, parts: &Parts) -> Result<Self, String> {
        let promise = Code::of(contract)?;
        let mut numbers = vec![0, 1];
        for rule in [contract].into_iter().chain(&parts.items) {
            for expr in rule.requires.iter().chain([answer(rule)?]) {
                written_numbers(expr, &mut numbers);
            }
        }
        for call in &parts.repeats {
            for expr in [answer(&call.start)?, answer(&call.step)?] {
                written_numbers(expr, &mut numbers);
            }
        }
        numbers.sort_unstable();
        numbers.dedup();
        let signed = contract.params.iter().any(|param| param.ty == Type::I32);
        let range = |name: &str, ty: &Type, rules: &[Contract]| {
            let mut range = match ty {
                Type::Bool => (0, 1),
                _ => axiom_parser::word_range(*ty == Type::I32, contract.wide),
            };
            for clause in rules.iter().flat_map(|rule| &rule.requires) {
                narrow(clause, name, &mut range);
            }
            range
        };
        let own = std::slice::from_ref(contract);
        let shown = contract
            .params
            .len()
            .checked_sub(parts.repeats.len() * HIDDEN)
            .ok_or("a promise lost its hidden inputs")?;
        let list = contract.list.clone();
        let (ranges, lists) = match &list {
            None => (
                contract.params[..shown]
                    .iter()
                    .map(|param| range(&param.name, &param.ty, own))
                    .collect(),
                Vec::new(),
            ),
            Some(rule) => {
                let numbers = rule.params.iter().filter(|(_, list)| !list).count();
                let word = if signed { Type::I32 } else { Type::U32 };
                (
                    contract.params[..numbers]
                        .iter()
                        .map(|param| range(&param.name, &param.ty, own))
                        .collect(),
                    rule.params
                        .iter()
                        .filter(|(_, list)| *list)
                        .map(|(name, _)| range(name, &word, &parts.items))
                        .collect(),
                )
            }
        };
        Ok(Self {
            tries: (SEARCH_NODES / promise.nodes.max(1)).min(SEARCH_TRIES),
            promise,
            ranges,
            lists,
            numbers,
            list,
            items: parts.items.iter().map(Code::of).collect::<Result<_, _>>()?,
            loops: parts
                .repeats
                .iter()
                .map(|call| Loop::of(contract, call))
                .collect::<Result<_, _>>()?,
            facts: parts
                .facts
                .iter()
                .chain(&parts.steps)
                .map(|fact| lowered(contract, fact))
                .collect::<Result<_, _>>()?,
            signed,
            left: Cell::new(0),
            random: 0x9E37_79B9_7F4A_7C15,
            accepted_any: false,
        })
    }

    /// Whether every input of the contract is one of the promise's own, so
    /// what Z3 says of them needs no second look.
    fn exact(&self) -> bool {
        self.list.is_none() && self.loops.is_empty()
    }

    fn next(&mut self) -> u64 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        self.random
    }

    /// `nodes` more for a loop, unless that is too many.
    fn spend(&self, nodes: usize) -> Option<()> {
        let left = self.left.get().checked_sub(nodes);
        self.left.set(left.unwrap_or(0));
        left.map(|_| ())
    }

    /// Every input of the contract for `picked`: the lists folded and the
    /// repeated steps really run. `None` where a rule refuses its items, or the
    /// search does not go.
    fn inputs(&self, picked: &Picked) -> Option<Vec<u64>> {
        let mut inputs: Vec<u64> = picked.numbers.iter().map(|value| word(*value)).collect();
        if let Some(rule) = &self.list {
            self.fold(rule, picked, &mut inputs)?;
        }
        let first = inputs.len();
        inputs.resize(first + self.loops.len() * HIDDEN, 0);
        for (index, call) in self.loops.iter().enumerate() {
            let args: Result<Vec<u64>, String> = call
                .args
                .iter()
                .map(|arg| arg.try_eval_bits(&inputs, bits()))
                .collect();
            // No answer: a `-` in an input goes below 0, or the rule refuses
            // it. No fact is about it then.
            let Some((mut answer, args)) = args
                .ok()
                .and_then(|args| Some((call.start.run(&args)?, args)))
            else {
                continue;
            };
            // A count below 0 runs no step, as in emitted code.
            let count = value(args[call.count], self.signed).max(0) as u64;
            if count > MOST_STEPS {
                return None;
            }
            self.spend(count as usize * call.step.nodes)?;
            let mut before = 0;
            let mut step = args;
            step.push(0);
            for number in 0..count {
                if call.counted {
                    step[call.count] = number;
                }
                before = answer;
                *step.last_mut()? = answer;
                answer = call.step.run(&step)?;
            }
            inputs[first + index * HIDDEN] = answer;
            inputs[first + index * HIDDEN + 1] = before;
        }
        Some(inputs)
    }

    /// Adds the length of the lists and their totals, as emitted code does.
    fn fold(&self, rule: &ListRule, picked: &Picked, inputs: &mut Vec<u64>) -> Option<()> {
        let length = picked.lists.first().map_or(0, Vec::len);
        self.spend(length * self.items.iter().map(|item| item.nodes).sum::<usize>())?;
        inputs.push(length as u64);
        let base = inputs.len();
        for ((item, fold), uses) in self.items.iter().zip(&rule.folds).zip(&rule.uses) {
            let totals: Vec<u64> = uses.iter().map(|&other| inputs[base + other]).collect();
            let mut total: Option<u64> = None;
            for place in 0..length {
                let (mut numbers, mut lists) = (picked.numbers.iter(), picked.lists.iter());
                let mut args = Vec::with_capacity(rule.params.len() + totals.len());
                for (_, list) in &rule.params {
                    args.push(word(if *list {
                        *lists.next()?.get(place)?
                    } else {
                        *numbers.next()?
                    }));
                }
                args.extend(&totals);
                let answer = item.run(&args)?;
                let key = |word| value(word, self.signed);
                total = Some(match (fold, total) {
                    (_, None) => answer,
                    (Fold::Sum, Some(total)) => total.wrapping_add(answer) & mask(),
                    (Fold::Min, Some(total)) if key(total) <= key(answer) => total,
                    (Fold::Max, Some(total)) if key(total) >= key(answer) => total,
                    _ => answer,
                });
            }
            inputs.push(total.unwrap_or(0));
        }
        Some(())
    }

    /// The inputs `picked` gives, when every rule accepts them.
    fn accepted(&self, picked: &Picked) -> Result<Option<Vec<u64>>, String> {
        let Some(inputs) = self.inputs(picked) else {
            return Ok(None);
        };
        if !self.promise.accepts(&inputs) {
            return Ok(None);
        }
        // The proof rests on these. One that does not hold for real numbers
        // would leave inputs out of the promise.
        if let Some(wrong) = (self.facts.iter())
            .position(|fact| !matches!(fact.try_eval_bits(&inputs, bits()), Ok(1)))
        {
            return Err(format!(
                "Tenet assumed something wrong about a rule that repeats (fact {wrong}, inputs {inputs:?}); please report this"
            ));
        }
        Ok(Some(inputs))
    }

    fn broken(&self, picked: &Picked) -> Result<Option<Vec<u64>>, String> {
        Ok(self
            .accepted(picked)?
            .filter(|inputs| matches!(self.promise.answer.try_eval_bits(inputs, bits()), Ok(0))))
    }

    fn run(&mut self, tries: usize) -> Result<Option<Example>, String> {
        // An empty range means no input; Z3 is asked to confirm it.
        if (self.ranges.iter().chain(&self.lists)).any(|(low, high)| low > high) {
            return Ok(None);
        }
        self.left
            .set(LOOP_NODES / (self.tries / tries.max(1)).max(1));
        let mut picked = Picked {
            numbers: Vec::with_capacity(self.ranges.len()),
            lists: Vec::new(),
        };
        for _ in 0..tries {
            self.pick_all(&mut picked);
            let Some(inputs) = self.accepted(&picked)? else {
                if self.left.get() == 0 {
                    break;
                }
                continue;
            };
            self.accepted_any = true;
            if matches!(self.promise.answer.try_eval_bits(&inputs, bits()), Ok(0)) {
                return self.nearest_zero(picked).map(Some);
            }
        }
        Ok(None)
    }

    fn pick_all(&mut self, picked: &mut Picked) {
        picked.numbers.clear();
        picked.lists.clear();
        for index in 0..self.ranges.len() {
            let value = self.pick(self.ranges[index], &picked.numbers);
            picked.numbers.push(value);
        }
        let Some((least, most)) = self.list.as_ref().map(|rule| (rule.least, rule.max)) else {
            return;
        };
        let most = most.min(MOST_ITEMS.max(least));
        // Short lists show most mistakes; the longest reach the totals' ends.
        let length = match self.next() % 8 {
            0 => most,
            1 => least + self.next() % (most.saturating_sub(least) + 1),
            _ => least + self.next() % 4,
        }
        .clamp(least.min(most), most);
        // One number for every item reaches the ends of the totals.
        let same = self.next().is_multiple_of(4);
        let mut earlier = picked.numbers.clone();
        for index in 0..self.lists.len() {
            let mut list = Vec::with_capacity(length as usize);
            for _ in 0..length {
                let value = match list.first() {
                    Some(first) if same => *first,
                    _ => self.pick(self.lists[index], &earlier),
                };
                earlier.push(value);
                list.push(value);
            }
            picked.lists.push(list);
        }
    }

    fn pick(&mut self, (low, high): (i128, i128), earlier: &[i128]) -> i128 {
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

    /// What Z3 found, if it is real: the hidden inputs are what the rules
    /// answer. For lists only their totals are known, so none is confirmed.
    fn confirm(&mut self, inputs: Vec<u64>) -> Result<Option<Example>, String> {
        if self.list.is_some() {
            return Ok(None);
        }
        self.left.set(LOOP_NODES);
        let picked = Picked {
            numbers: inputs
                .iter()
                .zip(&self.ranges)
                .map(|(word, (low, _))| value(*word, *low < 0))
                .collect(),
            lists: Vec::new(),
        };
        if self.exact() || self.broken(&picked)?.is_some() {
            return self.nearest_zero(picked).map(Some);
        }
        Ok(None)
    }

    /// `picked` with fewer items and each number as near to 0 as halving
    /// finds while the promise stays broken, so the example shown is easy to
    /// follow.
    fn nearest_zero(&self, mut picked: Picked) -> Result<Example, String> {
        self.left.set(self.left.get().max(LOOP_NODES / 10));
        loop {
            let before = picked.clone();
            let mut place = 0;
            while place < picked.lists.first().map_or(0, Vec::len) {
                let mut fewer = picked.clone();
                for list in &mut fewer.lists {
                    list.remove(place);
                }
                let allowed = (self.list.as_ref())
                    .is_some_and(|rule| fewer.lists[0].len() as u64 >= rule.least);
                if allowed && self.broken(&fewer)?.is_some() {
                    picked = fewer;
                } else {
                    place += 1;
                }
            }
            for index in 0..picked.numbers.len() {
                let start = picked.numbers[index];
                picked.numbers[index] = self.halve(start, self.ranges[index], |value| {
                    let mut tried = picked.clone();
                    tried.numbers[index] = value;
                    Ok(self.broken(&tried)?.is_some())
                })?;
            }
            for list in 0..picked.lists.len() {
                for place in 0..picked.lists[list].len() {
                    let start = picked.lists[list][place];
                    picked.lists[list][place] = self.halve(start, self.lists[list], |value| {
                        let mut tried = picked.clone();
                        tried.lists[list][place] = value;
                        Ok(self.broken(&tried)?.is_some())
                    })?;
                }
            }
            if picked == before {
                break;
            }
        }
        // Real: it was accepted, or Z3 found it for a promise with no
        // hidden input.
        let inputs = match self.inputs(&picked) {
            Some(inputs) => inputs,
            None => picked.numbers.iter().map(|value| word(*value)).collect(),
        };
        let words = |list: &Vec<i128>| list.iter().map(|value| word(*value)).collect();
        Ok(Example {
            inputs,
            lists: picked.lists.iter().map(words).collect(),
        })
    }

    /// The value nearest 0 between it and `works` that halving finds.
    fn halve(
        &self,
        mut works: i128,
        (low, high): (i128, i128),
        breaks: impl Fn(i128) -> Result<bool, String>,
    ) -> Result<i128, String> {
        let mut fails = 0.clamp(low, high.max(low));
        if breaks(fails)? {
            return Ok(fails);
        }
        // Every move halves the way to a value known to break it.
        while (works - fails).abs() > 1 {
            let middle = fails + (works - fails) / 2;
            if breaks(middle)? {
                works = middle;
            } else {
                fails = middle;
            }
        }
        Ok(works)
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
        check(
            &promise(inputs, needs, condition, suffix),
            &Parts::default(),
            10_000,
        )
        .unwrap()
    }

    fn broken(inputs: Vec<u64>) -> Outcome {
        Outcome::Broken(Example {
            inputs,
            lists: Vec::new(),
        })
    }

    #[test]
    fn a_promise_holds_only_when_proven() {
        let fee = |days: &str| format!("(m * min({days}, 30) * 5 / 10000)");
        let needs = ["m <= 10000000", "b <= 365", "a <= b"];
        let holds = format!("{} <= {}", fee("a"), fee("b"));
        assert_eq!(decide("m, a, b", &needs, &holds, ""), Outcome::Holds);
        let broken = format!("{} >= {}", fee("a"), fee("b"));
        let Outcome::Broken(Example { inputs, .. }) = decide("m, a, b", &needs, &broken, "") else {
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
        assert_eq!(outcome, broken(vec![428_571_429]));
        let outcome = decide("x", &needs, "x * 7 + 3 is not 3000000005", "");
        assert_eq!(outcome, Outcome::Holds);
    }

    #[test]
    fn no_accepted_input_is_not_a_kept_promise() {
        let contract = promise("a, b", &["a <= 10", "b <= 10"], "a <= 10", "");
        let needs = ["a <= 10", "b <= 10", "a * 2 > b + 20"];
        let empty = promise("a, b", &needs, "a <= 10", "");
        assert_eq!(
            check(&empty, &Parts::default(), 10_000).unwrap(),
            Outcome::NoInput
        );
        assert_eq!(
            check(&contract, &Parts::default(), 10_000).unwrap(),
            Outcome::Holds
        );
    }

    #[test]
    fn negative_and_big_numbers_are_searched_at_their_own_width() {
        let needs = ["a >= -100", "a <= 100"];
        let outcome = decide("a", &needs, "a > -7", " can be negative");
        assert_eq!(outcome, broken(vec![u64::from(-7i32 as u32)]));
        assert_eq!(
            decide("a", &needs, "a * a >= 0", " can be negative"),
            Outcome::Holds
        );
        let needs = ["a <= 1000000000000"];
        let outcome = decide("a", &needs, "a < 5000000000", " with big numbers");
        assert_eq!(outcome, broken(vec![5_000_000_000]));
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
        let outcome = check(&contract, &Parts::default(), 100).unwrap();
        assert!(matches!(outcome, Outcome::Unknown(_)), "{outcome:?}");
    }

    #[test]
    fn a_run_repeats_exactly() {
        let find = || decide("a, b", &["a <= 9999", "b <= 9999"], "a * b < 777777", "");
        assert!(matches!(find(), Outcome::Broken(_)));
        assert_eq!(find(), find());
    }
}
