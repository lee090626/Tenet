//! `tenet prove pay.policy.ts`: proves that TypeScript functions keep the
//! policies written about them, or shows an input for which they do not.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use axiom_ts::{
    Call, Change, Code, Input, LIMIT, Problem, Ran, Report, STACK_BYTES, Value, Verdict,
};
use serde_json::{Map, json};

const DEFAULT_TIMEOUT_MS: u32 = 10_000;

const EXPECTED: &str = "prove expects a policy file: tenet prove <name.policy.ts> [--base <git ref>] [--json] [--timeout-ms N]";

struct Options {
    policies: PathBuf,
    base: Option<String>,
    json: bool,
    timeout_ms: u32,
}

fn options(args: &[String]) -> Result<Options, String> {
    let (mut policies, mut base, mut json, mut timeout_ms) = (None, None, false, None);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--json" if !json => json = true,
            "--base" if base.is_none() => {
                let name = args.next().filter(|name| !name.starts_with('-'));
                base = Some(
                    name.ok_or("--base expects a git branch, tag or commit")?
                        .clone(),
                );
            }
            "--timeout-ms" if timeout_ms.is_none() => {
                let value = args.next().and_then(|value| value.parse().ok());
                timeout_ms = Some(value.ok_or("prove timeout must be a u32 millisecond value")?);
            }
            path if !path.starts_with('-') && policies.is_none() => {
                policies = Some(PathBuf::from(path));
            }
            _ => return Err(EXPECTED.to_string()),
        }
    }
    Ok(Options {
        policies: policies.ok_or(EXPECTED)?,
        base,
        json,
        timeout_ms: timeout_ms.unwrap_or(DEFAULT_TIMEOUT_MS),
    })
}

pub(crate) fn prove_command(args: &[String]) -> Result<(), String> {
    let options = options(args)?;
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(STACK_BYTES)
            .spawn_scoped(scope, || prove(&options))
            .map_err(|error| format!("cannot start a thread: {error}"))?
            .join()
            .map_err(|_| "the proof stopped unexpectedly; please report this".to_string())?
    })
}

fn prove(options: &Options) -> Result<(), String> {
    let mut code = Code::new(on_disk);
    let cannot_read =
        |problem: Problem| format!("{}: cannot read: {}", at(&problem), problem.message);
    let policies = code.policies(&options.policies).map_err(cannot_read);
    let reports = match policies {
        Ok(policies) => code.prove(&policies, options.timeout_ms)?,
        Err(error) if options.json => {
            println!(
                "{}",
                json!({ "ok": false, "error": error, "policies": [], "changes": [] })
            );
            return Err(error);
        }
        Err(error) => return Err(error),
    };
    let changes = match &options.base {
        Some(base) => {
            let mut before = Code::new(in_git(base, &options.policies)?);
            code.changes(&mut before, &options.policies, options.timeout_ms)?
        }
        None => Vec::new(),
    };
    let failures: Vec<String> = reports.iter().filter_map(failure).collect();
    if options.json {
        let report = json!({
            "ok": failures.is_empty(),
            "policies": reports.iter().map(policy_json).collect::<Vec<_>>(),
            "changes": changes.iter().map(change_json).collect::<Vec<_>>(),
        });
        println!("{report:#}");
    } else {
        for report in &reports {
            if report.verdict == Verdict::Holds {
                println!("holds: {}", report.policy.name);
                notes(report)
                    .iter()
                    .for_each(|note| println!("  note: {note}"));
            }
        }
        let base = options.base.as_deref().unwrap_or_default();
        for (path, change) in &changes {
            println!("since {base}: {}: {}", path.display(), change_text(change));
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

fn on_disk(path: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}

fn folder(path: &Path) -> &Path {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}

/// Reads files as they are in the commit `base` names.
fn in_git(
    base: &str,
    policies: &Path,
) -> Result<impl Fn(&Path) -> Result<Option<String>, String> + 'static, String> {
    let git = |folder: &Path, args: &[&str]| {
        Command::new("git")
            .arg("-C")
            .arg(folder)
            .args(args)
            .output()
            .map_err(|error| format!("cannot run git: {error}"))
    };
    let name = format!("{base}^{{commit}}");
    let found = git(
        folder(policies),
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &name,
        ],
    )?;
    if !found.status.success() {
        return Err(format!("git knows no branch, tag or commit `{base}` here"));
    }
    let commit = String::from_utf8_lossy(&found.stdout).trim().to_string();
    Ok(move |path: &Path| {
        let Some(name) = path.file_name().filter(|_| folder(path).is_dir()) else {
            return Ok(None);
        };
        // `./` starts from the folder git runs in.
        let object = format!("{commit}:./{}", name.to_string_lossy());
        let shown = git(folder(path), &["show", &object])?;
        if !shown.status.success() {
            return Ok(None);
        }
        String::from_utf8(shown.stdout)
            .map(Some)
            .map_err(|_| format!("{} is not text in {commit}", path.display()))
    })
}

fn at(problem: &Problem) -> String {
    format!("{}:{}", problem.file.display(), problem.line)
}

fn inputs_text(inputs: &[Input]) -> String {
    if inputs.is_empty() {
        return "  for every run, as it takes no input".into();
    }
    let all: Vec<String> = (inputs.iter())
        .map(|input| format!("{} = {}", input.name, input.value))
        .collect();
    format!("  for {}", all.join(", "))
}

fn call_text(name: &str, inputs: impl Iterator<Item = Value>) -> String {
    let inputs: Vec<String> = inputs.map(|value| value.to_string()).collect();
    format!("{name}({})", inputs.join(", "))
}

/// What is wrong with a policy that does not hold.
fn failure(report: &Report) -> Option<String> {
    let name = &report.policy.name;
    let place = format!("{}:{}", report.policy.file.display(), report.policy.line);
    Some(match &report.verdict {
        Verdict::Holds => return None,
        Verdict::Broken { inputs, calls } => {
            let mut lines = vec![
                format!("{place}: policy {name} is broken"),
                inputs_text(inputs),
            ];
            for Call {
                name,
                inputs,
                answer,
            } in calls
            {
                let call = call_text(name, inputs.iter().copied());
                lines.push(format!("  {call} is {answer}"));
            }
            lines.push("  change the code the policy calls, not the policy".into());
            lines.join("\n")
        }
        Verdict::Inexact {
            at: problem,
            inputs,
        } => format!(
            "{}: policy {name} is not proven: {}\n{}",
            at(problem),
            problem.message,
            inputs_text(inputs)
        ),
        Verdict::NoInput => format!(
            "{place}: policy {name} covers no input\n  the functions it calls refuse every input, so it says nothing"
        ),
        Verdict::Unknown(reason) => format!(
            "{place}: policy {name} is not proven: no input breaks it so far, but the proof did not finish ({reason})\n  give it more work with `--timeout-ms`, or split it into simpler policies"
        ),
        Verdict::Unreadable(problem) => format!(
            "{}: cannot read: {}\n  policy {name} needs this code",
            at(problem),
            problem.message
        ),
    })
}

/// What the proof does not cover.
fn notes(report: &Report) -> Vec<String> {
    let listed = |names: &[String]| names.join(", ");
    let mut notes = Vec::new();
    if !report.fractions.is_empty() {
        notes.push(format!(
            "proven for whole numbers only; the code does not refuse fractions in {} (`Number.isInteger`)",
            listed(&report.fractions)
        ));
    }
    if !report.unbounded.is_empty() {
        notes.push(format!(
            "proven for numbers up to {LIMIT} only; the code does not refuse larger ones in {}",
            listed(&report.unbounded)
        ));
    }
    notes
}

fn ran_text(ran: Ran) -> String {
    match ran {
        Ran::Answer(value) => value.to_string(),
        Ran::Throws => "an error".into(),
    }
}

fn change_text(change: &Change) -> String {
    match change {
        Change::NewFile => "this file is new".into(),
        Change::Policies => "the policies changed".into(),
        Change::Removed(name) => format!("{name} is no longer exported"),
        Change::Inputs {
            name,
            before,
            after,
        } => format!("{name} took {before} and now takes {after}"),
        Change::Answer {
            name,
            inputs,
            before,
            after,
        } => format!(
            "{} was {} and is now {}",
            call_text(name, inputs.iter().map(|input| input.value)),
            ran_text(*before),
            ran_text(*after)
        ),
        Change::Unclear { name, reason } => format!("{name} is not compared: {reason}"),
    }
}

fn value_json(value: Value) -> serde_json::Value {
    match value {
        // Every number shown is whole and within the limit.
        Value::Number(number) => json!(number as i64),
        Value::Boolean(value) => json!(value),
        Value::Nothing => serde_json::Value::Null,
    }
}

fn inputs_json(inputs: &[Input]) -> serde_json::Value {
    let pairs = inputs
        .iter()
        .map(|input| (input.name.clone(), value_json(input.value)));
    serde_json::Value::Object(pairs.collect::<Map<_, _>>())
}

fn policy_json(report: &Report) -> serde_json::Value {
    let mut fields = json!({
        "policy": report.policy.name,
        "file": report.policy.file.display().to_string(),
        "line": report.policy.line,
        "notes": notes(report),
    });
    let place = |problem: &Problem| json!({ "file": problem.file.display().to_string(), "line": problem.line });
    let (result, more) = match &report.verdict {
        Verdict::Holds => ("holds", json!({})),
        Verdict::Broken { inputs, calls } => {
            let calls: Vec<_> = (calls.iter())
                .map(|call| {
                    json!({
                        "call": call_text(&call.name, call.inputs.iter().copied()),
                        "answer": value_json(call.answer),
                    })
                })
                .collect();
            (
                "is broken",
                json!({ "inputs": inputs_json(inputs), "calls": calls }),
            )
        }
        Verdict::Inexact { at, inputs } => (
            "is not proven",
            json!({ "reason": at.message, "at": place(at), "inputs": inputs_json(inputs) }),
        ),
        Verdict::NoInput => ("covers no input", json!({})),
        Verdict::Unknown(reason) => ("is not proven", json!({ "reason": reason })),
        Verdict::Unreadable(at) => (
            "cannot read",
            json!({ "reason": at.message, "at": place(at) }),
        ),
    };
    fields["result"] = json!(result);
    if let (Some(fields), serde_json::Value::Object(more)) = (fields.as_object_mut(), more) {
        fields.extend(more);
    }
    fields
}

fn change_json((path, change): &(PathBuf, Change)) -> serde_json::Value {
    let ran = |ran: &Ran| match ran {
        Ran::Answer(value) => json!({ "answer": value_json(*value) }),
        Ran::Throws => json!({ "throws": true }),
    };
    let mut fields = match change {
        Change::NewFile => json!({ "change": "new file" }),
        Change::Policies => json!({ "change": "policies" }),
        Change::Removed(name) => json!({ "change": "removed", "function": name }),
        Change::Inputs {
            name,
            before,
            after,
        } => json!({ "change": "inputs", "function": name, "before": before, "after": after }),
        Change::Answer {
            name,
            inputs,
            before,
            after,
        } => json!({
            "change": "answer", "function": name, "inputs": inputs_json(inputs),
            "before": ran(before), "after": ran(after),
        }),
        Change::Unclear { name, reason } => {
            json!({ "change": "not compared", "function": name, "reason": reason })
        }
    };
    fields["file"] = json!(path.display().to_string());
    fields
}
