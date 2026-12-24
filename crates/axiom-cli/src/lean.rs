//! Checks a rule's proof with Lean (`--lean`, issue #211).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use axiom_ami::Expr;
use axiom_parser::Contract;
use axiom_verify::lean::{LeanExport, export, export_split, splits_first};

/// What to try when Lean leaves a rule unproven.
pub const HINT_ADVICE: &str =
    "a `hint` line can help (docs/writing-specs.md, \"Proving with Lean\")";

pub enum Outcome {
    Proved,
    /// Lean rejected the theorem; holds Lean's output.
    Failed(String),
    /// Lean ran out of time or memory before deciding (`bv_decide`'s SAT
    /// solver or heartbeats); the rule is neither proven nor disproven.
    Unproven,
    /// The export does not translate this rule yet; holds the reason.
    NotCovered(String),
    /// The file was written but `lean` is not installed.
    Skipped,
}

impl Outcome {
    pub fn line(&self) -> String {
        match self {
            Outcome::Proved => "PROVED".to_string(),
            Outcome::Failed(_) => "FAILED".to_string(),
            Outcome::Unproven => "UNPROVEN (Lean timed out)".to_string(),
            Outcome::NotCovered(reason) => format!("NOT_COVERED ({reason})"),
            Outcome::Skipped => "SKIPPED (lean not found)".to_string(),
        }
    }
}

/// Writes the theorem to `path` (unless the rule is not covered) and runs
/// `lean` on it. A rule that divides by (or multiplies) an input with a small
/// range is split over that input's values from the start (`splits_first`):
/// each case then uses a fixed number, which `bv_decide` solves far faster
/// than a variable divisor. Unless the split is proved, the whole proof
/// decides: a timeout in one case can surface as FAILED (the case tactic's
/// `first` reports its last alternative's error, not "timed out"), so only
/// the whole proof may say FAILED or UNPROVEN.
/// Any other rule is proven whole first and split only after a timeout.
pub fn prove(contract: &Contract, candidate: &Expr, path: &Path) -> Result<Outcome, String> {
    if splits_first(contract, candidate)
        && let Some(split) = export_split(contract, candidate)
    {
        let outcome = check(split, path)?;
        if matches!(outcome, Outcome::Proved | Outcome::Skipped) {
            return Ok(outcome);
        }
        return check(export(contract, candidate), path);
    }
    let outcome = check(export(contract, candidate), path)?;
    if !matches!(outcome, Outcome::Unproven) {
        return Ok(outcome);
    }
    match export_split(contract, candidate) {
        Some(split) => check(split, path),
        None => Ok(outcome),
    }
}

/// The most `lean` processes at once: each takes 0.3 to 1.2 GB.
const MAX_JOBS: usize = 4;

/// Proves every `(rule, answer, path)` with several `lean` processes at a
/// time. `report` gets the outcomes in the rules' order, each as soon as it
/// and those before it are known. The first error stops the rest.
pub fn prove_all(
    rules: &[(&Contract, &Expr, PathBuf)],
    mut report: impl FnMut(usize, Outcome),
) -> Result<(), String> {
    let next = AtomicUsize::new(0);
    let (sender, outcomes) = mpsc::channel();
    std::thread::scope(|scope| {
        for _ in 0..cores().min(MAX_JOBS).min(rules.len()) {
            let (next, sender) = (&next, sender.clone());
            scope.spawn(move || {
                while let Some((index, (contract, candidate, path))) = {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    rules.get(index).map(|rule| (index, rule))
                } {
                    let outcome = prove(contract, candidate, path);
                    if outcome.is_err() {
                        next.store(rules.len(), Ordering::Relaxed);
                    }
                    if sender.send((index, outcome)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(sender);
        let mut waiting = BTreeMap::new();
        let mut reported = 0;
        for (index, outcome) in outcomes {
            waiting.insert(index, outcome);
            while let Some(outcome) = waiting.remove(&reported) {
                report(reported, outcome?);
                reported += 1;
            }
        }
        // A rule before the failed one may not have been tried.
        waiting
            .into_values()
            .try_for_each(|outcome| outcome.map(|_| ()))
    })
}

fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, |cores| cores.get())
}

/// `lean` on `path`. Several run at once and the SAT solver's time limit counts
/// real time, so each gets only half of the cores unless the user says otherwise.
///
/// Lean gives each theorem a thread, and reserves 1 GB for its stack. With 50
/// cases Linux then refuses to start the SAT solver ("not enough memory"),
/// however much is free, so each gets a stack of 64 MB.
fn lean(path: &Path) -> Command {
    const THREADS: &str = "LEAN_NUM_THREADS";
    let mut command = Command::new("lean");
    command.arg("--tstack=65536").arg(path);
    if std::env::var_os(THREADS).is_none() {
        command.env(THREADS, (cores() / 2).max(1).to_string());
    }
    command
}

fn check(export: LeanExport, path: &Path) -> Result<Outcome, String> {
    let source = match export {
        LeanExport::Source(source) => source,
        LeanExport::NotCovered(reason) => return Ok(Outcome::NotCovered(reason)),
    };
    crate::write_file(path, source)?;
    Ok(match lean(path).output() {
        Err(_) => Outcome::Skipped,
        Ok(run) if run.status.success() => Outcome::Proved,
        Ok(run) => {
            let output = format!(
                "{}{}",
                String::from_utf8_lossy(&run.stdout),
                String::from_utf8_lossy(&run.stderr)
            );
            if output.contains("timed out") || output.contains("maximum number of heartbeats") {
                Outcome::Unproven
            } else {
                Outcome::Failed(output)
            }
        }
    })
}
