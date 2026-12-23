//! What an agent relies on: the one-page guide is right, and nothing that was
//! not checked looks checked.

use crate::support;
use support::{axiom, axiom_output, temp_project};

const CONFIG: &str = "[project]\nentry = \"rules.ax\"\nemit = \"js\"\n";
const RULE: &str = "half(price)\n  else -> price / 2\n";

/// Every rule in the guide builds as printed, with its examples and promises.
#[test]
fn the_guide_prints_rules_that_build() {
    let dir = temp_project("guide", &[("tenet.toml", CONFIG)]);
    let (ok, guide, _) = axiom_output(&dir, &["guide"]);
    assert!(ok);
    let rules: Vec<&str> = guide
        .split("```\n")
        .filter(|block| block.contains("\n  else -> "))
        .collect();
    assert_eq!(rules.len(), 3, "{guide}");
    std::fs::write(dir.join("rules.ax"), rules.join("\n")).unwrap();
    let (ok, out) = axiom(&dir, &["build"]);
    assert!(ok, "{out}");
    assert!(guide.lines().count() <= 110, "the guide is one page");
    std::fs::remove_dir_all(dir).unwrap();
}

/// A file no `from` line reaches was never read, so a pass would be false.
#[test]
fn a_rule_file_nothing_uses_fails_the_check_and_the_build() {
    let dir = temp_project(
        "unread",
        &[
            ("tenet.toml", CONFIG),
            ("rules.ax", RULE),
            ("lib/tax.ax", "this is not a rule"),
        ],
    );
    for command in ["check", "build"] {
        let (ok, out) = axiom(&dir, &[command]);
        assert!(!ok, "{out}");
        assert!(out.contains("tax.ax: NOT CHECKED"), "{out}");
        assert!(out.contains("from name: rule"), "{out}");
        assert!(!out.contains("verified: true"), "{out}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn files_that_belong_to_something_else_are_left_out() {
    let dir = temp_project(
        "unread-other",
        &[
            ("tenet.toml", CONFIG),
            ("rules.ax", &format!("from lib/tax: tax\n\n{RULE}")),
            ("lib/tax.ax", "tax(price)\n  else -> price / 10\n"),
            (
                "promises.ax",
                "from rules: half\n\npromise small(price)\n  half(price) <= price\n",
            ),
            (
                "main-promises.ax",
                "from rules: half\n\npromise small(price)\n  half(price) <= price\n",
            ),
            ("other/tenet.toml", CONFIG),
            ("other/rules.ax", "not read"),
            ("dist/old.ax", "not read"),
            (".hidden/old.ax", "not read"),
            ("node_modules/pkg/old.ax", "not read"),
        ],
    );
    // A copy of the main branch's promises, named on the command line.
    let (ok, out) = axiom(&dir, &["check", "--promises", "main-promises.ax"]);
    assert!(ok, "{out}");
    let (ok, out) = axiom(&dir, &["check"]);
    assert!(
        !ok && out.contains("main-promises.ax: NOT CHECKED"),
        "{out}"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

/// The code computes the answer as the rule writes it.
#[test]
fn the_generated_code_is_the_written_answer() {
    let rule = "eight(price)\n  need price <= 1000\n  else -> price * 8\n";
    let dir = support::build_rules("as-written", rule, "js");
    let code = std::fs::read_to_string(dir.join("dist/contracts.js")).unwrap();
    assert!(code.contains("8") && !code.contains("<< 3"), "{code}");
    std::fs::remove_dir_all(dir).unwrap();
}
