//! Checks a project's promises (`promises.ax`) against its proven rules.

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use axiom_parser::{Contract, Param, SpecExpr, Type};
use axiom_project::{LinkedPromise, Project};
use axiom_verify::promise::{self, Example, Outcome};

const TIMEOUT_MS: u32 = 10_000;

/// Checks the project's own promises file, and `given` as if it were that
/// file: with `given` from the main branch, a change to the rules is held to
/// the promises it started from, whatever it did to the file since. Call it
/// only once the rules are proven: it takes each rule's answer as given.
pub(crate) fn check(project: &Project, given: Option<&Path>) -> Result<(), String> {
    let mut sources = Vec::new();
    if let Some(path) = given {
        let source = std::fs::read_to_string(path)
            .map_err(|error| format!("cannot read promises {}: {error}", path.display()))?;
        sources.push((path.to_path_buf(), source));
    }
    if let Some(source) = project.promises_source()?
        && !sources.iter().any(|(_, given)| *given == source)
    {
        sources.push((project.promises_path(), source));
    }
    let mut failures = Vec::new();
    for (shown, source) in &sources {
        match project.link_promises(source, shown) {
            Ok(promises) => failures.extend(check_file(shown, &promises)?),
            Err(error) => failures.push(error),
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

/// How a promise turned out. `Undefined` holds what shows an input for which a
/// `-` in the promise itself goes below 0.
#[derive(Clone)]
enum Decided {
    As(Outcome),
    Undefined(String),
}

fn decide(promise: &LinkedPromise) -> Result<Decided, String> {
    for (defined, parts) in &promise.defined {
        match promise::check(defined, parts, TIMEOUT_MS)? {
            Outcome::Holds => {}
            Outcome::Broken(found) => {
                // One about an item has no calls that take that item alone.
                let whole = defined.name == promise.contract.name;
                let shown = if whole {
                    example(promise, &found)
                } else {
                    inputs(defined, &[], &found)
                };
                return Ok(Decided::Undefined(shown));
            }
            other => return Ok(Decided::As(other)),
        }
    }
    promise::check(&promise.contract, &promise.parts, TIMEOUT_MS).map(Decided::As)
}

/// Prints each promise that holds; returns what is wrong with the others.
fn check_file(shown: &Path, promises: &[LinkedPromise]) -> Result<Vec<String>, String> {
    let next = AtomicUsize::new(0);
    let outcomes: Mutex<Vec<Option<Result<Decided, String>>>> =
        Mutex::new(vec![None; promises.len()]);
    let workers = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(promises.len());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some((index, promise)) = {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    promises.get(index).map(|promise| (index, promise))
                } {
                    let outcome = decide(promise);
                    outcomes.lock().expect("promise outcomes lock")[index] = Some(outcome);
                }
            });
        }
    });
    let outcomes = outcomes.into_inner().expect("promise outcomes lock");
    let mut failures = Vec::new();
    for (promise, outcome) in promises.iter().zip(outcomes) {
        let name = &promise.name;
        let at = format!("{}:{}", shown.display(), promise.line);
        let outcome = outcome
            .ok_or_else(|| format!("{at}: promise {name} was not checked"))?
            .map_err(|error| format!("{at}: promise {name}: {error}"))?;
        match outcome {
            Decided::Undefined(shown) => failures.push(format!(
                "{at}: promise {name} has a `-` that goes below 0\n{shown}\nhint: add a `need` line that rules this input out, or compare sums instead (`a <= b + c`)"
            )),
            Decided::As(Outcome::Holds) => println!("promise holds: {name}"),
            Decided::As(Outcome::Broken(inputs)) => failures.push(format!(
                "{at}: promise {name} is broken\n{}\nhint: fix the rules; change the promise only if it is not what you want to hold",
                example(promise, &inputs)
            )),
            Decided::As(Outcome::NoInput) => failures.push(format!(
                "{at}: promise {name} covers no input\nhint: no input meets its `need` lines and those of every rule it names"
            )),
            Decided::As(Outcome::Unknown(reason)) => failures.push(format!(
                "{at}: promise {name} is not proven: no input breaks it so far, but the proof did not finish ({reason})\nhint: add `need` lines, or split it into simpler promises"
            )),
        }
    }
    Ok(failures)
}

/// The input `found`, as the promise names it.
fn inputs(contract: &Contract, items: &[Contract], found: &Example) -> String {
    let mut numbers = contract.params.iter().zip(&found.inputs);
    let mut lists = found.lists.iter();
    let own: Vec<(String, bool)> = match &contract.list {
        Some(rule) => rule.params.clone(),
        None => (contract.params.iter())
            .map(|param| (param.name.clone(), false))
            // The hidden ones: `grow__answer1`.
            .take_while(|(name, _)| !hidden(name))
            .collect(),
    };
    let shown: Vec<String> = own
        .iter()
        .filter_map(|(name, list)| {
            let value = if *list {
                // The item rules know what kind of value an item is.
                let rule = items.first().unwrap_or(contract);
                let whole = Param {
                    name: name.clone(),
                    ty: match contract.params.first() {
                        Some(param) if param.ty == Type::I32 => Type::I32,
                        _ => Type::U32,
                    },
                };
                let param = rule.params.iter().find(|p| p.name == *name);
                let values: Vec<String> = (lists.next()?.iter())
                    .map(|value| crate::shown_input(rule, param.unwrap_or(&whole), *value))
                    .collect();
                format!("[{}]", values.join(","))
            } else {
                let (param, value) = numbers.next()?;
                crate::shown_input(contract, param, *value)
            };
            Some(format!("{}={value}", crate::diff::dotted(name)))
        })
        .collect();
    format!("  for {}", shown.join(", "))
}

fn hidden(name: &str) -> bool {
    name.contains("__answer") || name.contains("__before")
}

/// The inputs that break a promise, and what each rule it names answers.
fn example(promise: &LinkedPromise, found: &Example) -> String {
    let contract = &promise.contract;
    let mut lines = vec![inputs(contract, &promise.parts.items, found)];
    for call in &promise.calls {
        let shown = |param, arg| {
            let value = promise::evaluate(contract, arg, &found.inputs)?;
            Ok(crate::shown_input(&call.callee, param, value))
        };
        let args: Result<Vec<String>, String> = match &call.callee.list {
            // Its lists first became totals; name the list it was given.
            Some(rule) => {
                let mut numbers = call.callee.params.iter().zip(&call.args);
                rule.params
                    .iter()
                    .map(|(_, list)| {
                        if *list {
                            return Ok(list_given(promise, call).unwrap_or_else(|| "..".into()));
                        }
                        let (param, arg) = numbers.next().ok_or("an input is missing")?;
                        shown(param, arg)
                    })
                    .collect()
            }
            None => (call.callee.params.iter().zip(&call.args))
                .map(|(param, arg)| shown(param, arg))
                .collect(),
        };
        // A call given a value below 0 has no answer to show.
        if let (Ok(args), Ok(answer)) = (
            args,
            promise::evaluate(contract, &call.answer, &found.inputs),
        ) {
            lines.push(format!(
                "  {}({}) is {}",
                crate::diff::dotted(&call.rule),
                args.join(", "),
                crate::answer_text(&call.callee, answer)
            ));
        }
    }
    lines.join("\n")
}

/// The one list of the promise whose totals `call` takes, if it is one.
fn list_given(promise: &LinkedPromise, call: &axiom_project::PromiseCall) -> Option<String> {
    let rule = promise.contract.list.as_ref()?;
    let lists = || {
        (rule.params.iter())
            .filter(|(_, list)| *list)
            .map(|(name, _)| name)
    };
    if lists().count() == 1 {
        return lists().next().cloned();
    }
    // The numbers, the length, then the totals.
    let folds = rule.params.len() - lists().count() + 1;
    let mut given = lists().filter(|list| {
        call.args.iter().any(|arg| {
            let SpecExpr::Ident(total) = arg else {
                return false;
            };
            (promise.contract.params[folds..].iter())
                .zip(&promise.parts.items)
                .filter(|(param, _)| param.name == *total)
                .filter_map(|(_, item)| item.result_value())
                .any(|taken| mentions(taken, list))
        })
    });
    let one = given.next()?;
    given.next().is_none().then(|| one.clone())
}

fn mentions(expr: &SpecExpr, name: &str) -> bool {
    matches!(expr, SpecExpr::Ident(own) if own == name)
        || expr.children().any(|child| mentions(child, name))
}
