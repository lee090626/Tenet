//! `tenet diff old.ax new.ax`: what changed between two versions of a rule
//! file, rule by rule (issue #286). It succeeds only when nothing changed.

use axiom_parser::{Contract, DeclarationKind, Span};
use axiom_verify::diff::{
    Comparison, Found, compare, incomparable, renamed_types, renumbered_answers,
};

const DEFAULT_TIMEOUT_MS: u32 = 10_000;

pub(crate) fn diff_command(args: &[String]) -> Result<(), String> {
    let (old, new, timeout_ms) = match args {
        [old, new] => (old, new, DEFAULT_TIMEOUT_MS),
        [old, new, flag, value] if flag == "--timeout-ms" => {
            let timeout = value
                .parse()
                .map_err(|_| "diff timeout must be a u32 millisecond value")?;
            (old, new, timeout)
        }
        _ => return Err("diff expects two files: tenet diff <old.ax> <new.ax>".to_string()),
    };
    let old = rules(old)?;
    let new = rules(new)?;

    let mut changed = 0;
    let mut undecided = 0;
    for rule in &new {
        let name = &rule.name;
        let Some(before) = old.iter().find(|rule| &rule.name == name) else {
            println!("added: {name}");
            changed += 1;
            continue;
        };
        match outcome(before, rule, timeout_ms) {
            Outcome::Unchanged => println!("unchanged: {name}"),
            Outcome::Same => println!("same: {name} (proven for every input it accepts)"),
            Outcome::Changed(lines) => {
                println!("changed: {name}");
                lines.iter().for_each(|line| println!("  {line}"));
                changed += 1;
            }
            Outcome::Undecided(reason) => {
                println!("not compared: {name}: {reason}");
                undecided += 1;
            }
        }
    }
    for rule in &old {
        if !new.iter().any(|other| other.name == rule.name) {
            println!("removed: {}", rule.name);
            changed += 1;
        }
    }
    match (changed, undecided) {
        (0, 0) => Ok(()),
        (_, 0) => Err(format!("rules changed: {changed}")),
        _ => Err(format!(
            "rules changed: {changed}, not compared: {undecided}"
        )),
    }
}

/// A rule as the user wrote it, and the contracts it became: several for a
/// rule over lists of any length, a `repeat` rule or a rule that calls itself.
struct Rule {
    name: String,
    contracts: Vec<Contract>,
}

/// The rules in the file at `path` and in the files its `from` lines bring in:
/// a build exports them all. A rule from another file is named with that file
/// (`fee (fees.ax)`), since two files may each have a rule of one name.
fn rules(path: &str) -> Result<Vec<Rule>, String> {
    let project = axiom_project::load_file(path)?;
    let entry = &project.config.entry;
    let folder = entry.parent().unwrap_or(entry);
    let mut rules = Vec::new();
    // The file itself is linked last; its rules are reported first.
    for file in project.files.iter().rev() {
        let contracts: Vec<Contract> = project
            .contracts
            .iter()
            .filter(|linked| &linked.source == file)
            .map(|linked| linked.contract.clone())
            .filter(|contract| contract.kind != DeclarationKind::Extern)
            .collect();
        let mut found = grouped(contracts);
        if file != entry {
            let shown = file.strip_prefix(folder).unwrap_or(file).display();
            for rule in &mut found {
                rule.name = format!("{} ({shown})", rule.name);
            }
        }
        rules.extend(found);
    }
    if rules.is_empty() {
        return Err(format!("{path}: no rules to compare"));
    }
    Ok(rules)
}

/// The contracts of one file as the rules the user wrote there.
fn grouped(mut contracts: Vec<Contract>) -> Vec<Rule> {
    for contract in &mut contracts {
        // Where a line stands is not part of what the rule says.
        contract.requires_spans.fill(Span { line: 0, column: 0 });
        contract.ensures_spans.fill(Span { line: 0, column: 0 });
    }
    // The contract that carries the rule's own name, and its helpers' names.
    let owners: Vec<(String, Vec<String>)> = contracts
        .iter()
        .filter_map(|contract| {
            let list = contract.list.as_ref();
            let repeat = contract.repeat.as_ref();
            list.map(|rule| (rule.name.clone(), rule.items.clone()))
                .or_else(|| repeat.map(|rule| (rule.name.clone(), vec![rule.start.clone()])))
                .map(|(name, helpers)| (name, [vec![contract.name.clone()], helpers].concat()))
        })
        .collect();
    let mut rules: Vec<Rule> = Vec::new();
    for contract in contracts {
        let owner = owners
            .iter()
            .find(|(_, parts)| parts.contains(&contract.name));
        let name = match owner {
            Some((name, _)) => name.clone(),
            // `use settle for 4` writes one function per transfer.
            None if contract.kind == DeclarationKind::Function => "settle".to_string(),
            None => dotted(&contract.name),
        };
        match rules.iter_mut().find(|rule| rule.name == name) {
            Some(rule) => rule.contracts.push(contract),
            None => rules.push(Rule {
                name,
                contracts: vec![contract],
            }),
        }
    }
    rules
}

/// `quote__total`, the rule for one field of a record, as `quote.total`.
pub(crate) fn dotted(name: &str) -> String {
    name.replace("__", ".")
}

enum Outcome {
    /// The two versions say the same thing word for word, once the rules they
    /// use are written out. Nothing needs proving, whatever kind of rule it is.
    Unchanged,
    /// Written another way, and proven to answer the same.
    Same,
    Changed(Vec<String>),
    Undecided(String),
}

fn outcome(old: &Rule, new: &Rule, timeout_ms: u32) -> Outcome {
    if old.contracts == new.contracts {
        return Outcome::Unchanged;
    }
    let pairs = || old.contracts.iter().zip(&new.contracts);
    if let Some(reason) = pairs().find_map(|(old, new)| incomparable(old, new)) {
        return Outcome::Undecided(reason);
    }
    let ([old], [new]) = (old.contracts.as_slice(), new.contracts.as_slice()) else {
        return Outcome::Undecided("this kind of rule is not supported yet".to_string());
    };
    match compare(old, new, timeout_ms) {
        Ok(result) if result.is_same() && api_changes(old, new).is_empty() => Outcome::Same,
        Ok(result) => describe(old, new, &result),
        Err(reason) => Outcome::Undecided(reason),
    }
}

/// What callers of the generated code see change even when no answer does.
fn api_changes(old: &Contract, new: &Contract) -> Vec<String> {
    let numbers = renumbered_answers(old, new)
        .into_iter()
        .map(|(name, was, now)| {
            format!("answer {name} is number {now} in generated code, was {was}")
        });
    let types = renamed_types(old, new)
        .into_iter()
        .map(|(was, now)| format!("type {was} is now {now}, also in generated code"));
    numbers.chain(types).collect()
}

fn describe(old: &Contract, new: &Contract, result: &Comparison) -> Outcome {
    let inputs = |values: &[u64]| {
        let shown: Vec<String> = new
            .params
            .iter()
            .zip(values)
            .map(|(param, value)| {
                let value = super::shown_input(new, param, *value);
                format!("{} = {value}", dotted(&param.name))
            })
            .collect();
        shown.join(", ")
    };
    let mut lines = Vec::new();
    let mut unknown = Vec::new();
    match &result.changed {
        Found::At(change) => lines.push(format!(
            "{}: before {}, after {}",
            inputs(&change.inputs),
            super::answer_text(old, change.old),
            super::answer_text(new, change.new)
        )),
        Found::Unknown(reason) => unknown.push(format!("answers not compared: {reason}")),
        Found::Never => match &result.shared {
            Found::Never => lines.push("no input is accepted by both versions".to_string()),
            Found::At(_) => {}
            Found::Unknown(reason) => unknown.push(format!(
                "cannot tell whether both versions accept any input: {reason}"
            )),
        },
    }
    for (found, what) in [
        (&result.refused, "no longer accepted"),
        (&result.accepted, "newly accepted"),
    ] {
        match found {
            Found::At(values) => lines.push(format!("{what}: {}", inputs(values))),
            Found::Unknown(reason) => {
                unknown.push(format!("cannot tell whether an input is {what}: {reason}"));
            }
            Found::Never => {}
        }
    }
    lines.extend(api_changes(old, new));
    if lines.is_empty() {
        return Outcome::Undecided(unknown.join("; "));
    }
    if result.changed == Found::Never && matches!(result.shared, Found::At(_)) {
        lines.push("every input both versions accept gets the same answer (proven)".to_string());
    }
    lines.extend(unknown);
    Outcome::Changed(lines)
}
