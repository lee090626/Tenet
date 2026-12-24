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
            (".hidden.ax", "neither is this"),
            ("OLD.AX", "nor this"),
        ],
    );
    for command in ["check", "build"] {
        let (ok, out) = axiom(&dir, &[command]);
        assert!(!ok, "{out}");
        for file in ["tax.ax", ".hidden.ax", "OLD.AX"] {
            assert!(out.contains(&format!("{file}: NOT CHECKED")), "{out}");
        }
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

/// Types are written out where they are used, so their file is not proven; one
/// that also holds a rule is, or that rule would look checked.
#[test]
fn a_file_of_types_is_used_and_its_rules_still_count() {
    let types = "type Size = small | large\n";
    let dir = temp_project(
        "unread-types",
        &[
            ("tenet.toml", CONFIG),
            (
                "rules.ax",
                "from types: Size\n\nfee(size: Size)\n  size is small -> 1\n  else -> 2\n",
            ),
            ("types.ax", types),
        ],
    );
    let (ok, out) = axiom(&dir, &["check"]);
    assert!(ok, "{out}");
    let with_rule = format!("{types}\nhalf(a)\n  else -> a / 2\n");
    std::fs::write(dir.join("types.ax"), with_rule).unwrap();
    let (ok, out) = axiom(&dir, &["check"]);
    assert!(!ok && out.contains("types.ax: NOT CHECKED"), "{out}");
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

/// `tenet check FILE` for a file that is more than one rule that stands alone.
#[test]
fn check_takes_a_file_with_several_rules() {
    let rules = "half(price)\n  else -> price / 2\n\nquarter(price)\n  else -> half(price) / 2\n  example quarter(8) is 2\n";
    let dir = temp_project("check-file", &[("rules.ax", rules)]);
    let (ok, out) = axiom(&dir, &["check", "rules.ax"]);
    assert!(ok && out.contains("contracts: 2"), "{out}");
    // Every mistake shows, and none is in the way of another.
    let wrong = "type Tier = basic | gold\n\nrate(tier: Tier)\n  tier is basic => 0\n  else -> 5\n\nhalf(price)\n  return price / 2\n\ntwice(x)\n  else -> x * 2\n";
    std::fs::write(dir.join("rules.ax"), wrong).unwrap();
    let (ok, out) = axiom(&dir, &["check", "rules.ax"]);
    assert!(!ok);
    for part in ["line 4:", "line 8:", "twice: `*` may go outside"] {
        assert!(out.contains(part), "{part} in {out}");
    }
    // In a project, its promises count too.
    std::fs::write(dir.join("rules.ax"), rules).unwrap();
    std::fs::write(dir.join("tenet.toml"), CONFIG).unwrap();
    let promise = "from rules: half\n\npromise less(a)\n  half(a) < a\n";
    std::fs::write(dir.join("promises.ax"), promise).unwrap();
    for file in ["rules.ax", "promises.ax"] {
        let (ok, out) = axiom(&dir, &["check", file]);
        assert!(
            !ok && out.contains("promise less is broken"),
            "{file}: {out}"
        );
    }
    // A draft the project does not use has nothing to do with them.
    std::fs::write(dir.join("draft.ax"), rules).unwrap();
    let (ok, out) = axiom(&dir, &["check", "draft.ax"]);
    assert!(ok && out.contains("contracts: 2"), "{out}");
    std::fs::remove_dir_all(dir).unwrap();
}
