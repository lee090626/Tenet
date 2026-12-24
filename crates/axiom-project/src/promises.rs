//! `promises.ax`: conditions between the answers of a project's rules.
//!
//! A promise covers every input that all the rules it names accept. That
//! range is read from the rules and never from the promise, so a rule that
//! starts to accept more inputs is held to the promise for those too.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axiom_parser::{
    BinaryOp, Contract, DeclarationKind, Fold, ListRule, Module, Param, Span, SpecExpr, Type,
};
use axiom_verify::promise::{HIDDEN, Parts, Repeated};

use super::{
    ContractId, ImportCache, ModuleInfo, Project, Size, canonical, inlined_size, link_project,
    parse_at, resolve_import, result_body, substitute, visit_module, within,
};

/// The promises file, beside the project file.
pub const PROMISES: &str = "promises.ax";

/// A rule a promise names, with the inputs it passes.
#[derive(Debug, Clone, PartialEq)]
pub struct PromiseCall {
    /// The rule, as the promise writes it.
    pub rule: String,
    pub callee: Contract,
    /// Each input and the answer, over the promise's own inputs.
    pub args: Vec<SpecExpr>,
    pub answer: SpecExpr,
}

#[derive(Debug, Clone)]
pub struct LinkedPromise {
    pub name: String,
    pub line: usize,
    /// Answers 1 where the promise holds and 0 elsewhere, for the inputs that
    /// meet the promise's `need` lines and every rule it names.
    pub contract: Contract,
    pub parts: Parts,
    /// Each answers 1 where every `-` the promise itself writes stays at 0 or
    /// above, for the same inputs; elsewhere the promise means nothing. None
    /// when it writes none; for a promise over lists of any length, also one
    /// for each total it takes of their items.
    pub defined: Vec<(Contract, Parts)>,
    pub calls: Vec<PromiseCall>,
}

impl Project {
    /// The `.ax` files in the project folder whose rules this project does not
    /// check. A file that only gives types to the others has none. Folders that
    /// are another project, build output or hidden are left out, and so are
    /// links.
    pub fn unread_files(&self) -> Result<Vec<PathBuf>, String> {
        let root = canonical(&self.config.root)?;
        let promises = root.join(PROMISES);
        let mut unread = Vec::new();
        let mut folders = vec![root.clone()];
        while let Some(folder) = folders.pop() {
            let read = |error| format!("cannot read {}: {error}", folder.display());
            for entry in fs::read_dir(&folder).map_err(read)? {
                let entry = entry.map_err(read)?;
                let kind = entry.file_type().map_err(read)?;
                let path = entry.path();
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if kind.is_dir() {
                    let skipped = name.starts_with('.')
                        || matches!(&*name, "dist" | "target" | "node_modules");
                    if !skipped && super::config_in(&path).is_none() {
                        folders.push(path);
                    }
                } else if kind.is_file()
                    && path
                        .extension()
                        .is_some_and(|extension| extension.eq_ignore_ascii_case("ax"))
                    && path != promises
                    && !self.files.contains(&path)
                {
                    unread.push(path);
                }
            }
        }
        if !unread.is_empty() {
            let named = self.named_files(&root);
            unread.retain(|path| !(named.contains(path) && holds_no_rule(path, &root)));
        }
        unread.sort();
        Ok(unread)
    }

    /// Every file the `from` lines of this project reach. One named only for
    /// its types is not in `files`: its types are written out where it is used.
    fn named_files(&self, root: &Path) -> HashSet<PathBuf> {
        let mut named = HashSet::new();
        let mut left = self.files.clone();
        left.push(root.join(PROMISES));
        while let Some(path) = left.pop() {
            if !named.insert(path.clone()) {
                continue;
            }
            // Read only files the load could read too.
            if within(root, &path).is_err() {
                continue;
            }
            let Ok(source) = fs::read_to_string(&path) else {
                continue;
            };
            left.extend(
                axiom_parser::from_files(&source)
                    .iter()
                    .filter_map(|file| canonical(&super::from_path(&path, file).ok()?).ok()),
            );
        }
        named
    }

    /// Where the project's promises file is, or would be.
    pub fn promises_path(&self) -> PathBuf {
        self.config.root.join(PROMISES)
    }

    /// The text of the project's promises file, if it has one. A rule file
    /// that has this name and no promises is not one.
    pub fn promises_source(&self) -> Result<Option<String>, String> {
        let path = self.promises_path();
        // A link that leads nowhere is an error below, not a missing file.
        if path.symlink_metadata().is_err() {
            return Ok(None);
        }
        let real = canonical(&path)?;
        within(&canonical(&self.config.root)?, &real)?;
        let source = fs::read_to_string(&real)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        if self.files.contains(&real) && !axiom_parser::has_promises(&source) {
            return Ok(None);
        }
        Ok(Some(source))
    }

    /// Links the promises in `source` to this project's rules, as if `source`
    /// were the project's promises file. Errors name the file as `shown`.
    pub fn link_promises(&self, source: &str, shown: &Path) -> Result<Vec<LinkedPromise>, String> {
        let root = canonical(&self.config.root)?;
        let path = root.join(PROMISES);
        self.link_promises_at(source, &root, &path)
            .map_err(|error| {
                as_written(
                    &error.replace(&path.display().to_string(), &shown.display().to_string()),
                )
            })
    }

    fn link_promises_at(
        &self,
        source: &str,
        root: &Path,
        path: &Path,
    ) -> Result<Vec<LinkedPromise>, String> {
        let at = |line: usize, message: String| format!("{}:{line}: {message}", path.display());
        if self.files.iter().any(|file| file == path) {
            return Err(format!(
                "{}: this project uses {PROMISES} as a rule file; rename it to keep promises there",
                path.display()
            ));
        }
        let file = axiom_parser::promise_file(source)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let mut cache = ImportCache::default();
        let mut modules = Vec::new();
        visit_module(
            &self.config.entry,
            &mut modules,
            &mut Vec::new(),
            &mut cache,
            root,
        )?;
        // The rules proven and the rules the promises are about must be one.
        let same = modules.len() == self.files.len()
            && modules.iter().all(|module| {
                self.source_contents.get(&module.path) == Some(&module.source_contents)
            });
        if !same {
            return Err("a rule file changed while it was being checked; run it again".to_string());
        }
        // Show the user's own line, not the rule it was read as.
        let prefix = format!("{}: ", path.display());
        let own_line = |error: String| match error.strip_prefix(&prefix) {
            Some(error) => format!(
                "{prefix}{}",
                axiom_parser::promise_error(error.to_string(), source)
            ),
            None => error,
        };
        let mut module = parse_at(path, &file.rules, &mut cache, root).map_err(own_line)?;
        for import in &module.imports {
            let target = resolve_import(path, import)?;
            if !modules.iter().any(|module| module.path == target) {
                return Err(at(
                    import.span.line,
                    format!(
                        "{} is not used by {}, so its rules are not built",
                        import.path,
                        self.config.entry.display()
                    ),
                ));
            }
        }
        let mut repeats = repeated(path, &mut module, &modules)?;
        modules.push(ModuleInfo {
            path: path.to_path_buf(),
            module,
            source_contents: Arc::from(file.rules.as_bytes()),
            fingerprint: 0,
        });
        let linked = link_project(self.config.clone(), modules).map_err(own_line)?;

        let mut promises = Vec::new();
        let own: Vec<&Contract> = (linked.contracts.iter())
            .filter(|own| own.source == path)
            .map(|own| &own.contract)
            .collect();
        // Read with the promise that takes their totals.
        let items: HashSet<&String> = (own.iter())
            .filter_map(|contract| contract.list.as_ref())
            .flat_map(|rule| &rule.items)
            .collect();
        for contract in own.iter().filter(|own| !items.contains(&own.name)) {
            let name = match &contract.list {
                Some(rule) => &rule.name,
                None => &contract.name,
            };
            // A promise about each item of a list is one contract per item.
            let written = file
                .promises
                .iter()
                .filter(|promise| {
                    name.strip_prefix(&promise.name)
                        .is_some_and(|rest| rest.is_empty() || rest.starts_with('_'))
                })
                .max_by_key(|promise| promise.name.len())
                .ok_or_else(|| format!("{}: no promise is named {name}", path.display()))?;
            let named = |error| at(written.line, format!("promise {name}: {error}"));
            let linking = || Linking::new(&linked, path, contract);
            let mut parts = Parts::default();
            let mut defined = Vec::new();
            for item in contract.list.iter().flat_map(|rule| &rule.items) {
                let item = (own.iter().find(|own| own.name == *item))
                    .ok_or_else(|| named(format!("{item} is not linked")))?;
                let (item, checked) = linking().item((*item).clone()).map_err(named)?;
                parts.items.push(item);
                defined.extend(checked.map(|checked| (checked, Parts::default())));
            }
            let calls = repeats.remove(&contract.name).unwrap_or_default();
            let mut promise = linking()
                .promise((*contract).clone(), parts, calls, written.line)
                .map_err(named)?;
            promise.defined.splice(0..0, defined);
            promises.push(promise);
        }
        // Each promise written must be checked: a missing one must not pass.
        if let Some(lost) = file.promises.iter().find(|written| {
            !promises
                .iter()
                .any(|promise: &LinkedPromise| promise.line == written.line)
        }) {
            return Err(at(
                lost.line,
                format!("promise {} cannot be checked", lost.name),
            ));
        }
        Ok(promises)
    }
}

/// Whether the file at `path` reads as one with no rule and no page.
fn holds_no_rule(path: &Path, root: &Path) -> bool {
    fs::read_to_string(path).is_ok_and(|source| {
        parse_at(path, &source, &mut ImportCache::default(), root)
            .is_ok_and(|module| module.contracts.is_empty() && module.pages.is_empty())
    })
}

/// Whether the contract's numbers can be negative.
fn signed(contract: &Contract) -> bool {
    contract.return_type == Type::I32 || contract.params.iter().any(|param| param.ty == Type::I32)
}

/// A call of a rule that repeats, as a promise writes it.
struct RepeatedCall {
    /// The rule, as the promise names it.
    rule: String,
    /// The file that holds it, and its start and step there.
    file: PathBuf,
    start: String,
    step: String,
    args: Vec<SpecExpr>,
    /// The input that stands for the answer; the one after it holds the answer
    /// one step earlier.
    answer: String,
    before: String,
}

/// Replaces each call of a rule that repeats, or calls itself, in the promises
/// of `module` by hidden inputs: such a rule has no one expression to put in
/// place of a call. Returns the calls of each promise, inner ones first.
fn repeated(
    path: &Path,
    module: &mut Module,
    others: &[ModuleInfo],
) -> Result<HashMap<String, Vec<RepeatedCall>>, String> {
    // By the name used here: the file, the start and the step.
    let mut rules: HashMap<String, (PathBuf, Contract, Contract)> = HashMap::new();
    for import in &mut module.imports {
        let target = resolve_import(path, import)?;
        let Some(other) = others.iter().find(|other| other.path == target) else {
            continue;
        };
        let contracts = &other.module.contracts;
        let mut kept = (Vec::new(), Vec::new());
        for (name, alias) in import.names.iter().zip(&import.aliases) {
            let step = contracts
                .iter()
                .find(|c| c.repeat.as_ref().is_some_and(|rule| rule.name == *name));
            let start = step
                .and_then(|step| step.repeat.as_ref())
                .and_then(|rule| contracts.iter().find(|c| c.name == rule.start));
            if let (Some(start), Some(step)) = (start, step) {
                rules.insert(
                    alias.as_ref().unwrap_or(name).clone(),
                    (target.clone(), start.clone(), step.clone()),
                );
            } else {
                kept.0.push(name.clone());
                kept.1.push(alias.clone());
            }
        }
        (import.names, import.aliases) = kept;
    }
    let mut found = HashMap::new();
    if rules.is_empty() {
        return Ok(found);
    }
    let items: HashSet<String> = (module.contracts.iter())
        .filter_map(|contract| contract.list.as_ref())
        .flat_map(|rule| rule.items.clone())
        .collect();
    for contract in &mut module.contracts {
        let mut calls = Vec::new();
        for clause in contract.requires.iter_mut().chain(&mut contract.ensures) {
            *clause = hide(clause, &rules, &mut calls).map_err(|error| {
                format!("{}: promise {}: {error}", path.display(), contract.name)
            })?;
        }
        if let Some(call) = calls.first()
            && items.contains(&contract.name)
        {
            return Err(format!(
                "{}: `{}` repeats, so a promise cannot use it on each item of a list; name it outside `sum(...)`, `min(...)` and `max(...)`",
                path.display(),
                call.rule
            ));
        }
        for call in &calls {
            let ty = &rules[&call.rule].1.return_type;
            for name in [&call.answer, &call.before] {
                contract.params.push(Param {
                    name: name.clone(),
                    ty: ty.clone(),
                });
            }
        }
        found.insert(contract.name.clone(), calls);
    }
    Ok(found)
}

/// `expr` with each call of one of `rules` read from a hidden input.
fn hide(
    expr: &SpecExpr,
    rules: &HashMap<String, (PathBuf, Contract, Contract)>,
    calls: &mut Vec<RepeatedCall>,
) -> Result<SpecExpr, String> {
    fn names(expr: &SpecExpr, rules: &HashMap<String, (PathBuf, Contract, Contract)>) -> bool {
        matches!(expr, SpecExpr::Call(name, _) if rules.contains_key(name))
            || expr.children().any(|child| names(child, rules))
    }
    match expr {
        // A named value is not known outside its expression: write it out.
        SpecExpr::Let(name, value, body) if names(body, rules) => {
            let values = HashMap::from([(name.clone(), (**value).clone())]);
            hide(&substitute(body, &values), rules, calls)
        }
        SpecExpr::Call(name, args) if rules.contains_key(name) => {
            let args = args
                .iter()
                .map(|arg| hide(arg, rules, calls))
                .collect::<Result<Vec<_>, _>>()?;
            let (file, start, step) = &rules[name];
            if args.len() != start.params.len() {
                return Err(format!(
                    "{name} takes {} inputs, not {}",
                    start.params.len(),
                    args.len()
                ));
            }
            if let Some(same) = calls.iter().find(|c| c.rule == *name && c.args == args) {
                return Ok(SpecExpr::Ident(same.answer.clone()));
            }
            let number = calls.len() + 1;
            let answer = format!("{name}__answer{number}");
            calls.push(RepeatedCall {
                rule: name.clone(),
                file: file.clone(),
                start: start.name.clone(),
                step: step.name.clone(),
                args,
                answer: answer.clone(),
                before: format!("{name}__before{number}"),
            });
            Ok(SpecExpr::Ident(answer))
        }
        _ => expr.try_map_children(|child| hide(child, rules, calls)),
    }
}

/// `error` without what Tenet adds to a promise over lists: `__core` and
/// `__item1` after its name, and the hidden needs that end a name line.
fn as_written(error: &str) -> String {
    let lines = error.lines().map(|line| {
        let line = line.split(" __need ").next().unwrap_or(line);
        let line = line.replace("__core", "");
        let mut parts = line.split("__item");
        let mut out = parts.next().unwrap_or_default().to_string();
        for part in parts {
            out += part.trim_start_matches(|c: char| c.is_ascii_digit());
        }
        out
    });
    lines.collect::<Vec<_>>().join("\n")
}

fn binary(op: BinaryOp, left: SpecExpr, right: SpecExpr) -> SpecExpr {
    SpecExpr::Binary(op, Box::new(left), Box::new(right))
}

fn all(facts: impl IntoIterator<Item = SpecExpr>) -> SpecExpr {
    (facts.into_iter())
        .reduce(|all, next| binary(BinaryOp::And, all, next))
        .unwrap_or(SpecExpr::Bool(true))
}

/// `then` where `when` holds; says nothing, and reads nothing of `then`,
/// elsewhere.
fn only_if(when: SpecExpr, then: SpecExpr) -> SpecExpr {
    SpecExpr::If(
        Box::new(when),
        Box::new(then),
        Box::new(SpecExpr::Bool(true)),
    )
}

/// What is true of the hidden inputs of one call.
struct Known {
    rule: String,
    /// Its inputs are accepted, and no `-` in them goes below 0.
    accepted: SpecExpr,
    args: Vec<SpecExpr>,
    count: usize,
    signed: bool,
    /// The answer one step earlier is the rule's own answer for one less.
    chained: bool,
    answer: SpecExpr,
    before: SpecExpr,
}

impl Known {
    fn new(call: &RepeatedCall, args: Vec<SpecExpr>, made: &Repeated, no_minus: SpecExpr) -> Self {
        let Repeated { start, step, .. } = made;
        let (count, counted) = step
            .repeat
            .as_ref()
            .map_or((0, false), |rule| (rule.count, rule.counted));
        let values = named(start, &args);
        let needs = start.requires.iter().map(|need| substitute(need, &values));
        // In a rule that repeats, the step may read the count itself; then
        // its answers for one less take other steps.
        let reads = |contract: &Contract| {
            let name = &start.params[count].name;
            contract
                .result_value()
                .is_none_or(|body| super::mentions_name(body, name))
        };
        Self {
            rule: call.rule.clone(),
            accepted: all([no_minus].into_iter().chain(needs)),
            count,
            signed: start.params[count].ty == Type::I32,
            chained: counted || !(reads(start) || reads(step)),
            args,
            answer: SpecExpr::Ident(call.answer.clone()),
            before: SpecExpr::Ident(call.before.clone()),
        }
    }

    /// Only read where the count is at least 1.
    fn one_less(&self) -> SpecExpr {
        binary(
            if self.signed {
                BinaryOp::SubWrap
            } else {
                BinaryOp::SubChecked
            },
            self.args[self.count].clone(),
            SpecExpr::Number(1),
        )
    }

    /// The answer is the start's for 0 or less, else one step from the one before:
    /// what the rule promises of them, then how the step computes it.
    fn itself(&self, made: &Repeated) -> [SpecExpr; 2] {
        let of_start = named(&made.start, &self.args);
        let mut args = self.args.clone();
        if made.step.repeat.as_ref().is_some_and(|rule| rule.counted) {
            args[self.count] = self.one_less();
        }
        args.push(self.before.clone());
        let of_step = named(&made.step, &args);
        // The clause that states the answer, or the promises about it.
        let says = |rule: &Contract, values: &HashMap<String, SpecExpr>, states: bool| {
            let mut values = values.clone();
            values.insert("result".to_string(), self.answer.clone());
            let clauses = (rule.ensures.iter())
                .filter(|clause| clause.result_equality().is_some() == states)
                .map(|clause| substitute(clause, &values));
            clauses.collect::<Vec<_>>()
        };
        // The step's needs hold of the answer before: each answer keeps them.
        let kept = (made.step.requires.iter())
            .map(|need| substitute(need, &of_step))
            .chain(says(&made.step, &of_step, false));
        let either = |first: Vec<SpecExpr>, later: Vec<SpecExpr>| {
            only_if(
                self.accepted.clone(),
                SpecExpr::If(
                    Box::new(binary(
                        BinaryOp::Le,
                        self.args[self.count].clone(),
                        SpecExpr::Number(0),
                    )),
                    Box::new(all(first)),
                    Box::new(all(later)),
                ),
            )
        };
        let mut first = says(&made.start, &of_start, true);
        first.extend(says(&made.start, &of_start, false));
        [
            either(first, kept.collect()),
            either(Vec::new(), says(&made.step, &of_step, true)),
        ]
    }

    /// Calls of one rule: the same inputs give the same answer, and one more
    /// step starts from the answer of the one before.
    fn with(&self, other: &Known) -> Vec<SpecExpr> {
        if self.rule != other.rule {
            return Vec::new();
        }
        let same = |left: &[SpecExpr], right: &[SpecExpr]| {
            left.iter()
                .zip(right)
                .map(|(l, r)| binary(BinaryOp::Eq, l.clone(), r.clone()))
                .collect::<Vec<_>>()
        };
        let both = binary(BinaryOp::And, self.accepted.clone(), other.accepted.clone());
        let fact = |when: Vec<SpecExpr>, left: &SpecExpr, right: &SpecExpr| {
            only_if(
                both.clone(),
                only_if(all(when), binary(BinaryOp::Eq, left.clone(), right.clone())),
            )
        };
        let mut facts = vec![fact(
            same(&self.args, &other.args),
            &self.answer,
            &other.answer,
        )];
        for (more, less) in [(self, other), (other, self)] {
            if !more.chained {
                continue;
            }
            let mut args = more.args.clone();
            args[more.count] = more.one_less();
            facts.push(only_if(
                binary(
                    BinaryOp::Ge,
                    more.args[more.count].clone(),
                    SpecExpr::Number(1),
                ),
                fact(same(&args, &less.args), &more.before, &less.answer),
            ));
        }
        facts
    }
}

/// Where each item of one total is at most so many times that of another, so
/// are the totals; a largest item is at most the sum (`sum_le_sum` and what it
/// names in proofs/lean/Lists.lean). `contract` is a promise over lists,
/// `items` what it takes of each item. Numbers are at least 0.
fn lemmas(rule: &ListRule, contract: &Contract, items: &[Contract]) -> Vec<(Contract, SpecExpr)> {
    let most = if contract.wide {
        u64::MAX
    } else {
        u64::from(u32::MAX)
    };
    // The numbers, the length, then the totals.
    let numbers = rule.params.iter().filter(|(_, list)| !list).count();
    let input =
        |place: usize| (contract.params.get(place)).map(|p| SpecExpr::Ident(p.name.clone()));
    let mut found = Vec::new();
    for (left, right) in (0..items.len()).flat_map(|l| (0..items.len()).map(move |r| (l, r))) {
        if left == right || !rule.uses[left].is_empty() || !rule.uses[right].is_empty() {
            continue;
        }
        let (Some(less), Some(more)) = (items[left].result_value(), items[right].result_value())
        else {
            continue;
        };
        let (Some(length), Some(low), Some(high)) = (
            input(numbers),
            input(numbers + 1 + left),
            input(numbers + 1 + right),
        ) else {
            continue;
        };
        let product = |value: &SpecExpr, by: SpecExpr| binary(BinaryOp::MulWrap, value.clone(), by);
        // `then` where `value` times at most `by` stays a number.
        let fits = |value: &SpecExpr, by: u64, then: SpecExpr| {
            let limit = SpecExpr::Number(most / by.max(1));
            only_if(binary(BinaryOp::Le, value.clone(), limit), then)
        };
        let mut factors = vec![1];
        if (rule.folds[left], rule.folds[right]) == (Fold::Sum, Fold::Sum) {
            for clause in contract.requires.iter().chain(&contract.ensures) {
                factors_of(clause, &high, &mut factors);
            }
        }
        for by in factors {
            let fact = match (rule.folds[left], rule.folds[right]) {
                (Fold::Sum, Fold::Sum) => fits(
                    &high,
                    by,
                    binary(
                        BinaryOp::Le,
                        low.clone(),
                        product(&high, SpecExpr::Number(by)),
                    ),
                ),
                (Fold::Max, Fold::Sum | Fold::Max) | (Fold::Min, Fold::Min) => {
                    binary(BinaryOp::Le, low.clone(), high.clone())
                }
                (Fold::Sum, Fold::Max) => fits(
                    &high,
                    rule.max,
                    binary(BinaryOp::Le, low.clone(), product(&high, length.clone())),
                ),
                (Fold::Min, Fold::Sum) => fits(
                    &low,
                    rule.max,
                    binary(BinaryOp::Le, product(&low, length.clone()), high.clone()),
                ),
                _ => continue,
            };
            let mut item = items[left].clone();
            for need in &items[right].requires {
                if !item.requires.contains(need) {
                    item.requires.push(need.clone());
                    item.requires_spans.push(Span { line: 0, column: 0 });
                }
            }
            let holds = binary(
                BinaryOp::And,
                binary(
                    BinaryOp::Le,
                    more.clone(),
                    SpecExpr::Number(most / by.max(1)),
                ),
                binary(
                    BinaryOp::Le,
                    less.clone(),
                    product(more, SpecExpr::Number(by)),
                ),
            );
            item.ensures = vec![binary(
                BinaryOp::Eq,
                SpecExpr::Ident("result".to_string()),
                SpecExpr::If(
                    Box::new(holds),
                    Box::new(SpecExpr::Number(1)),
                    Box::new(SpecExpr::Number(0)),
                ),
            )];
            found.push((item, fact));
        }
    }
    found
}

/// The numbers `total` is multiplied by in `expr`.
fn factors_of(expr: &SpecExpr, total: &SpecExpr, found: &mut Vec<u64>) {
    if let SpecExpr::Binary(BinaryOp::MulWrap, left, right) = expr {
        for (one, other) in [(left, right), (right, left)] {
            if let SpecExpr::Number(by) = &**one
                && **other == *total
                && !found.contains(by)
            {
                found.push(*by);
            }
        }
    }
    for child in expr.children() {
        factors_of(child, total, found);
    }
}

/// The inputs of `rule`, by name, as `args` gives them.
fn named(rule: &Contract, args: &[SpecExpr]) -> HashMap<String, SpecExpr> {
    (rule.params.iter())
        .map(|param| param.name.clone())
        .zip(args.iter().cloned())
        .collect()
}

struct Linking<'a> {
    project: &'a Project,
    path: &'a Path,
    /// What the rules named so far need of the promise's inputs.
    needs: Vec<SpecExpr>,
    calls: Vec<PromiseCall>,
    /// The needs above that rest on no `-` the promise writes in an input.
    vouching: Vec<SpecExpr>,
    signed: bool,
    /// `a >= b` for each `a - b` the promise writes.
    differences: Vec<SpecExpr>,
}

impl<'a> Linking<'a> {
    fn new(project: &'a Project, path: &'a Path, contract: &Contract) -> Self {
        Self {
            project,
            path,
            needs: Vec::new(),
            calls: Vec::new(),
            vouching: Vec::new(),
            signed: signed(contract),
            differences: Vec::new(),
        }
    }

    /// `contract` as written, with the rule calls still in it.
    fn written(&self, contract: &Contract) -> Result<&'a Contract, String> {
        let id = ContractId {
            source: self.path.to_path_buf(),
            name: contract.name.clone(),
        };
        let summary = self.project.verification_summary(&id);
        Ok(&summary.ok_or("it is not linked")?.contract)
    }

    /// Reads the clauses of `written`.
    fn read(&mut self, written: &Contract) -> Result<(), String> {
        // A `need` line with a `-` of its own cannot vouch for that `-`: one
        // that goes below 0 would leave its inputs out of the promise.
        for need in &written.requires {
            let before = self.differences.len();
            let inlined = self.inline(need)?;
            if self.differences.len() == before {
                self.vouching.push(inlined);
            }
        }
        for clause in &written.ensures {
            self.inline(clause)?;
        }
        Ok(())
    }

    /// Adds what the rules named need to what `contract` needs.
    fn complete(&mut self, contract: &mut Contract) {
        for need in std::mem::take(&mut self.needs) {
            if !contract.requires.contains(&need) {
                contract.requires.push(need);
                contract.requires_spans.push(Span { line: 0, column: 0 });
            }
        }
    }

    /// `contract` answering 1 where no `-` of its own goes below 0, if it has
    /// any.
    fn defined(&mut self, contract: &Contract) -> Option<Contract> {
        if self.differences.is_empty() {
            return None;
        }
        let answer = SpecExpr::If(
            Box::new(all(std::mem::take(&mut self.differences))),
            Box::new(SpecExpr::Number(1)),
            Box::new(SpecExpr::Number(0)),
        );
        let mut defined = contract.clone();
        defined.requires = std::mem::take(&mut self.vouching);
        defined.requires_spans = vec![Span { line: 0, column: 0 }; defined.requires.len()];
        defined.ensures = vec![binary(
            BinaryOp::Eq,
            SpecExpr::Ident("result".to_string()),
            answer,
        )];
        Some(defined)
    }

    /// What a promise takes of each item of its lists: it covers only items
    /// that the rules it calls accept.
    fn item(mut self, mut contract: Contract) -> Result<(Contract, Option<Contract>), String> {
        self.read(self.written(&contract)?)?;
        self.complete(&mut contract);
        let defined = self.defined(&contract);
        Ok((contract, defined))
    }

    /// The hidden inputs of `calls`: what gives them, and what is true of them.
    fn repeats(&mut self, calls: &[RepeatedCall], contract: &Contract) -> Result<Parts, String> {
        let mut parts = Parts::default();
        let mut known: Vec<Known> = Vec::new();
        for call in calls {
            let rule = |name: &str| {
                self.project
                    .contracts
                    .iter()
                    .find(|linked| linked.source == call.file && linked.contract.name == name)
                    .map(|linked| linked.contract.clone())
                    .ok_or_else(|| format!("unknown rule {name}"))
            };
            let (start, step) = (rule(&call.start)?, rule(&call.step)?);
            self.same_numbers(&call.rule, &start, contract)?;
            let before = self.differences.len();
            let args = call
                .args
                .iter()
                .map(|arg| self.inline(arg))
                .collect::<Result<Vec<_>, _>>()?;
            let no_minus = all(self.differences[before..].iter().cloned());
            let sized: Vec<_> = args
                .iter()
                .map(|arg| (arg.clone(), Size::of(arg)))
                .collect();
            for part in [&start, &step] {
                let names: Vec<String> = part.params.iter().map(|p| p.name.clone()).collect();
                for clause in part.requires.iter().chain(&part.ensures) {
                    inlined_size(clause, &names, &sized).check(&call.rule)?;
                }
            }
            let vouches = self.differences.len() == before;
            let values = named(&start, &args);
            for need in &start.requires {
                self.need(substitute(need, &values), vouches);
            }
            let made = Repeated {
                start,
                step,
                args: args.clone(),
            };
            let next = Known::new(call, args.clone(), &made, no_minus);
            let [kept, step] = next.itself(&made);
            parts.facts.push(kept);
            parts.steps.push(step);
            for earlier in &known {
                parts.facts.extend(earlier.with(&next));
            }
            self.calls.push(PromiseCall {
                rule: call.rule.clone(),
                callee: made.start.clone(),
                args,
                answer: next.answer.clone(),
            });
            known.push(next);
            parts.repeats.push(made);
        }
        Ok(parts)
    }

    fn need(&mut self, need: SpecExpr, vouches: bool) {
        if vouches && !self.vouching.contains(&need) {
            self.vouching.push(need.clone());
        }
        if !self.needs.contains(&need) {
            self.needs.push(need);
        }
    }

    /// A rule's numbers are read as the promise reads its own.
    fn same_numbers(
        &self,
        name: &str,
        callee: &Contract,
        contract: &Contract,
    ) -> Result<(), String> {
        self.same_sign(name, callee)?;
        if callee.wide != contract.wide {
            return Err(format!(
                "write `with big numbers` after the inputs of both {name} and the promise, or of neither"
            ));
        }
        if callee.decimals != contract.decimals {
            return Err(format!(
                "{name} has {} decimal places and the promise {}; give both the same `with N decimals`",
                callee.decimals, contract.decimals
            ));
        }
        Ok(())
    }

    /// The rule's own comparisons would be read with the promise's sign.
    fn same_sign(&self, name: &str, callee: &Contract) -> Result<(), String> {
        if signed(callee) == self.signed {
            return Ok(());
        }
        Err(if self.signed {
            format!("{name} cannot be negative, so the promise must not say `can be negative`")
        } else {
            format!("{name} can be negative; write `can be negative` after the promise's inputs")
        })
    }

    fn promise(
        mut self,
        mut contract: Contract,
        parts: Parts,
        calls: Vec<RepeatedCall>,
        line: usize,
    ) -> Result<LinkedPromise, String> {
        let item = contract.list.as_ref().is_some_and(|rule| rule.each);
        if item || contract.repeat.is_some() {
            return Err(
                "it is about each item of a list; compare one number, like `max(prices) <= 100`"
                    .to_string(),
            );
        }
        if !(contract.params.iter())
            .all(|param| matches!(param.ty, Type::U32 | Type::I32 | Type::Bool))
        {
            return Err("its inputs must be numbers, choices or lists of them".to_string());
        }
        let parts = Parts {
            lemmas: match &contract.list {
                Some(rule) if !self.signed => lemmas(rule, &contract, &parts.items),
                _ => Vec::new(),
            },
            items: parts.items,
            ..self.repeats(&calls, &contract)?
        };
        self.read(self.written(&contract)?)?;
        if self.calls.is_empty() {
            return Err("it names no rule from another file".to_string());
        }
        // A list is only used through its totals, and hidden inputs are ours.
        let own = match &contract.list {
            Some(rule) => rule.params.iter().filter(|(_, list)| !list).count(),
            None => contract.params.len() - calls.len() * HIDDEN,
        };
        if let Some(unused) = contract.params[..own].iter().find(|param| {
            !self
                .calls
                .iter()
                .flat_map(|call| &call.args)
                .any(|arg| super::mentions_name(arg, &param.name))
        }) {
            return Err(format!(
                "its input `{}` is not passed to any rule; remove it",
                unused.name
            ));
        }
        self.complete(&mut contract);
        let defined = self.defined(&contract);
        let defined = defined.map(|defined| (defined, parts.clone()));
        Ok(LinkedPromise {
            name: match &contract.list {
                Some(rule) => rule.name.clone(),
                None => contract.name.clone(),
            },
            line,
            contract,
            parts,
            defined: defined.into_iter().collect(),
            calls: self.calls,
        })
    }

    /// `expr` with every rule call replaced by the rule's answer. Keeps each
    /// call, and what the rule needs of the inputs it is given.
    fn inline(&mut self, expr: &SpecExpr) -> Result<SpecExpr, String> {
        let SpecExpr::Call(name, args) = expr else {
            let expr = expr.try_map_children(|child| self.inline(child))?;
            if let SpecExpr::Binary(BinaryOp::SubChecked, left, right) = &expr {
                self.differences
                    .push(SpecExpr::Binary(BinaryOp::Ge, left.clone(), right.clone()));
            }
            return Ok(expr);
        };
        let mut subtracts = Vec::with_capacity(args.len());
        let args = args
            .iter()
            .map(|arg| {
                let before = self.differences.len();
                let arg = self.inline(arg)?;
                subtracts.push(self.differences.len() > before);
                let size = Size::of(&arg);
                Ok((arg, size))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let id = self
            .project
            .verification_callee_ids
            .get(self.path)
            .and_then(|names| names.get(name))
            .ok_or_else(|| format!("unknown rule {name}"))?;
        if id.source == self.path {
            return Err(format!(
                "it uses `{name}`, which is a promise and has no answer"
            ));
        }
        let callee = &self
            .project
            .contracts
            .iter()
            .find(|linked| ContractId::from(*linked) == *id)
            .ok_or_else(|| format!("unknown rule {name}"))?
            .contract;
        let rule = name.strip_suffix("__core").unwrap_or(name);
        if callee.kind != DeclarationKind::Contract
            || callee.repeat.is_some()
            || callee.list.as_ref().is_some_and(|list| list.each)
        {
            return Err(format!("{rule} does not answer one number"));
        }
        self.same_sign(rule, callee)?;
        let params: Vec<String> = callee.params.iter().map(|p| p.name.clone()).collect();
        let answer = result_body(callee)?;
        for body in callee.requires.iter().chain([answer]) {
            inlined_size(body, &params, &args).check(name)?;
        }
        let args: Vec<SpecExpr> = args.into_iter().map(|(arg, _)| arg).collect();
        let values = params.iter().cloned().zip(args.iter().cloned()).collect();
        for need in &callee.requires {
            // A need of an input with a `-` cannot vouch for that `-` either.
            let vouches = !params
                .iter()
                .zip(&subtracts)
                .any(|(param, subtracts)| *subtracts && super::mentions_name(need, param));
            self.need(substitute(need, &values), vouches);
        }
        let answer = substitute(answer, &values);
        let call = PromiseCall {
            rule: rule.to_string(),
            callee: callee.clone(),
            args,
            answer: answer.clone(),
        };
        if !self.calls.contains(&call) {
            self.calls.push(call);
        }
        Ok(answer)
    }
}
