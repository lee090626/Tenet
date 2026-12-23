//! Checks a project's promises (`promises.ax`) against its proven rules.

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use axiom_project::{LinkedPromise, Project};
use axiom_verify::promise::{self, Outcome};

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

/// How a promise turned out. `Undefined` holds an input for which a `-` in
/// the promise itself goes below 0.
#[derive(Clone)]
enum Decided {
    As(Outcome),
    Undefined(Vec<u64>),
}

fn decide(promise: &LinkedPromise) -> Result<Decided, String> {
    if let Some(defined) = &promise.defined {
        match promise::check(defined, TIMEOUT_MS)? {
            Outcome::Holds => {}
            Outcome::Broken(inputs) => return Ok(Decided::Undefined(inputs)),
            other => return Ok(Decided::As(other)),
        }
    }
    promise::check(&promise.contract, TIMEOUT_MS).map(Decided::As)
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
            Decided::Undefined(inputs) => failures.push(format!(
                "{at}: promise {name} has a `-` that goes below 0\n{}\nhint: add a `need` line that rules this input out, or compare sums instead (`a <= b + c`)",
                example(promise, &inputs)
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

/// The inputs that break a promise, and what each rule it names answers.
fn example(promise: &LinkedPromise, inputs: &[u64]) -> String {
    let contract = &promise.contract;
    let shown: Vec<String> = contract
        .params
        .iter()
        .zip(inputs)
        .map(|(param, value)| {
            let value = crate::shown_input(contract, param, *value);
            format!("{}={value}", crate::diff::dotted(&param.name))
        })
        .collect();
    let mut lines = vec![format!("  for {}", shown.join(", "))];
    for call in &promise.calls {
        let shown = |param, arg| {
            let value = promise::evaluate(contract, arg, inputs)?;
            Ok(crate::shown_input(&call.callee, param, value))
        };
        let args: Result<Vec<String>, String> = call
            .callee
            .params
            .iter()
            .zip(&call.args)
            .map(|(param, arg)| shown(param, arg))
            .collect();
        // A call given a value below 0 has no answer to show.
        if let (Ok(args), Ok(answer)) = (args, promise::evaluate(contract, &call.answer, inputs)) {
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
