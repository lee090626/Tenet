//! `tenet diff`: what it prints for each kind of change, that the input it
//! shows really gives the two answers, and that it succeeds only when nothing
//! changed (issue #286).

use crate::support;
use support::{axiom, axiom_output, example, temp_project};

/// Runs `tenet diff` on two versions: whether it succeeded, and its report.
fn diff(tag: &str, old: &str, new: &str) -> (bool, String) {
    let dir = temp_project(&format!("diff-{tag}"), &[("old.ax", old), ("new.ax", new)]);
    let (ok, report, error) = axiom_output(&dir, &["diff", "old.ax", "new.ax"]);
    assert_eq!(ok, error.is_empty(), "{report}{error}");
    (ok, report)
}

const FEE: &str = "fee(total)\n  need total <= 1000000\n  total >= 50000 -> 0\n  else -> 3000\n";

#[test]
fn a_changed_answer_is_shown_with_an_input_that_really_differs() {
    let new = FEE.replace(">= 50000", "> 50000");
    let (ok, report) = diff("answer", FEE, &new);
    assert!(!ok);
    assert_eq!(
        report,
        "changed: fee\n  total = 50000: before 0, after 3000\n"
    );
    let dir = temp_project("diff-replay", &[("old.ax", FEE), ("new.ax", &new)]);
    for (file, answer) in [("old.ax", "result: 0\n"), ("new.ax", "result: 3000\n")] {
        let (ok, text) = axiom(&dir, &["run", file, "--", "50000"]);
        assert!(ok && text.contains(answer), "{text}");
    }
}

#[test]
fn unchanged_and_rewritten_rules_succeed() {
    let moved = format!("# a note\n\n{FEE}");
    assert_eq!(
        diff("note", FEE, &moved),
        (true, "unchanged: fee\n".to_string())
    );
    let rewritten = "fee(total)\n  need total <= 1000000\n  total < 50000 -> 3000\n  else -> 0\n";
    let (ok, report) = diff("rewritten", FEE, rewritten);
    assert!(ok, "{report}");
    assert!(report.starts_with("same: fee"), "{report}");
}

#[test]
fn need_changes_and_added_and_removed_rules_are_told_apart() {
    let old = format!("{FEE}\ngone(a)\n  always -> a\n");
    let new = format!(
        "{}\nfresh(a)\n  always -> a\n",
        FEE.replace("1000000", "900000")
    );
    let (ok, report) = diff("need", &old, &new);
    assert!(!ok);
    assert_eq!(
        report,
        "changed: fee\n  no longer accepted: total = 900001\n  \
         every input both versions accept gets the same answer (proven)\n\
         added: fresh\nremoved: gone\n"
    );
}

#[test]
fn a_change_in_a_used_rule_reaches_the_rules_that_use_it() {
    let pay =
        "from fees: fee\n\npay(total)\n  need total <= 1000000\n  always -> total + fee(total)\n";
    let dir = temp_project(
        "diff-import",
        &[
            ("before/fees.ax", FEE),
            ("before/pay.ax", pay),
            ("after/fees.ax", &FEE.replace("3000", "2500")),
            ("after/pay.ax", pay),
        ],
    );
    let (ok, report, _) = axiom_output(&dir, &["diff", "before/pay.ax", "after/pay.ax"]);
    assert!(!ok);
    assert_eq!(
        report,
        "changed: pay\n  total = 0: before 3000, after 2500\n\
         changed: fee (fees.ax)\n  total = 0: before 3000, after 2500\n"
    );
}

/// A build exports the rules of every file, so a change to one that no rule
/// here uses still reaches callers.
#[test]
fn a_change_in_another_file_is_reported_even_when_unused() {
    let main = "from lib: g\n\nf(a)\n  need a <= 9\n  always -> a\n";
    let lib = "g(a)\n  need a <= 9\n  always -> a\n";
    let dir = temp_project(
        "diff-unused",
        &[
            ("before/m.ax", main),
            ("before/lib.ax", lib),
            ("after/m.ax", main),
            ("after/lib.ax", &lib.replace("-> a", "-> a * 2")),
            ("dropped/m.ax", main.trim_start_matches("from lib: g\n\n")),
        ],
    );
    let (ok, report, _) = axiom_output(&dir, &["diff", "before/m.ax", "after/m.ax"]);
    assert!(!ok);
    assert_eq!(
        report,
        "unchanged: f\nchanged: g (lib.ax)\n  a = 1: before 1, after 2\n"
    );
    let (ok, report, _) = axiom_output(&dir, &["diff", "before/m.ax", "dropped/m.ax"]);
    assert!(!ok);
    assert_eq!(report, "unchanged: f\nremoved: g (lib.ax)\n");
}

#[test]
fn a_renamed_choice_type_is_a_change_for_callers() {
    let old = "type Size = small | large\n\nfee(size: Size)\n  size is large -> 2\n  else -> 1\n";
    let (ok, report) = diff("type", old, &old.replace("Size", "Box"));
    assert!(!ok);
    assert!(report.contains("type Size is now Box"), "{report}");
}

#[test]
fn kinds_of_rule_it_cannot_compare_are_never_called_the_same() {
    for (name, from, to) in [
        ("any-length", "need n <= 1000", "need n <= 999"),
        ("repeat", "value * rate / 100", "rate * value / 100"),
        ("recursion", "need n <= 1000", "need n <= 999"),
    ] {
        let old = example(name);
        assert!(old.contains(from), "{name} has no `{from}`");
        let (ok, report) = diff(&format!("{name}-same"), &old, &old);
        assert!(ok && !report.contains("same:"), "{report}");
        let (ok, report) = diff(name, &old, &old.replace(from, to));
        assert!(!ok);
        assert!(report.contains("not compared: "), "{name}: {report}");
        assert!(!report.contains("same: "), "{name}: {report}");
    }
}

#[test]
fn division_by_an_input_and_nested_rounding_are_decided() {
    let old = "per_person(total, people)\n  need total <= 10000000\n  need people >= 1 and people <= 50\n  each = up(total / people)\n  always -> up(each / 100) * 100\n";
    let (_, report) = diff(
        "rounding",
        old,
        &old.replace("up(each / 100)", "round(each / 100)"),
    );
    assert!(report.contains("before 100, after 0"), "{report}");
    let rewritten = old.replace("up(total / people)", "(total + people - 1) / people");
    let (ok, report) = diff("rounding-same", old, &rewritten);
    assert!(ok, "{report}");
}

#[test]
fn values_are_shown_as_the_rule_writes_them() {
    let old = "type Size = small | large\n\nship(size: Size, weight) with 2 decimals\n  need weight <= 100\n  size is large -> 12.50\n  else -> 3\n";
    let (_, report) = diff("shown", old, &old.replace("12.50", "13"));
    assert!(
        report.contains("size = large, weight = 0.00: before 12.50, after 13.00"),
        "{report}"
    );
    // The text is the same, but `contracts.js` answers with its number.
    let old = "level(a)\n  a > 5 -> \"high\"\n  else -> \"low\"\n";
    let new = "level(a)\n  a <= 5 -> \"low\"\n  else -> \"high\"\n";
    let (ok, report) = diff("renumbered", old, new);
    assert!(!ok);
    assert!(
        report.contains("answer low is number 0 in generated code, was 1"),
        "{report}"
    );
}

#[test]
fn bad_arguments_and_files_are_refused() {
    let dir = temp_project("diff-bad", &[("a.ax", FEE), ("bad.ax", "fee(\n")]);
    for args in [
        &["diff", "a.ax"][..],
        &["diff", "a.ax", "missing.ax"],
        &["diff", "a.ax", "bad.ax"],
        &["diff", "a.ax", "a.ax", "--timeout-ms", "soon"],
    ] {
        let (ok, report, error) = axiom_output(&dir, args);
        assert!(!ok && report.is_empty() && !error.is_empty(), "{args:?}");
    }
}
