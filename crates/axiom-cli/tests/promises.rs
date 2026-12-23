//! `promises.ax`: which promises pass, what a broken one prints, and that no
//! change to the rules or to the promises file gets past `--promises`.

use crate::support;

use std::{fs, path::Path};

use axiom_verify::promise::{Outcome, check};
use support::{axiom, axiom_output, temp_project};

const CONFIG: &str = "[project]\nentry = \"rules.ax\"\nemit = \"js\"\n";

const RULES: &str = "\
goods(price, qty, tier)
  need price <= 1000
  need qty >= 1 and qty <= 10
  need tier <= 2
  always -> price * qty * (100 - tier * 5) / 100

refund(price, qty, tier, days)
  need price <= 1000
  need qty >= 1 and qty <= 10
  need tier <= 2
  need days <= 365
  days <= 7 -> goods(price, qty, tier)
  else -> 0
";

const PROMISES: &str = "\
from rules: goods, refund

promise refund_fits(price, qty, tier, days)
  refund(price, qty, tier, days) <= goods(price, qty, tier)
";

/// `RULES` with a tier 3 that gets back 1 more than it paid.
fn new_tier_paid_back_too_much() -> String {
    RULES.replace("tier <= 2", "tier <= 3").replace(
        "  days <= 7",
        "  tier is 3 -> goods(price, qty, tier) + 1\n  days <= 7",
    )
}

fn project(tag: &str, rules: &str, promises: &str) -> std::path::PathBuf {
    let files = [
        ("tenet.toml", CONFIG),
        ("rules.ax", rules),
        ("promises.ax", promises),
        (".main/promises.ax", PROMISES),
    ];
    temp_project(&format!("promises-{tag}"), &files)
}

/// `tenet check` on `rules` and `promises`: whether it passed, and all it printed.
fn checked(tag: &str, rules: &str, promises: &str) -> (bool, String) {
    axiom(&project(tag, rules, promises), &["check"])
}

/// The promises in tests/promises/`file` about a benchmark's rules, each
/// decided and compared with what its name says.
fn decide_all(tag: &str, rules: &str, file: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |path: &str| fs::read_to_string(root.join(path)).unwrap();
    let rules = read(&format!("../../benchmarks/agent-eval/{rules}/reference.ax"));
    let source = read(&format!("tests/promises/{file}"));
    let dir = project(tag, &rules, &source);
    let project = axiom_project::load(dir.join("tenet.toml")).unwrap();
    let promises = project
        .link_promises(&source, Path::new("promises.ax"))
        .unwrap();
    assert!(promises.len() >= 15, "{}", promises.len());
    std::thread::scope(|scope| {
        for promise in &promises {
            scope.spawn(move || {
                let outcome = check(&promise.contract, 60_000).unwrap();
                let name = &promise.name;
                if name.starts_with("holds_") {
                    assert_eq!(outcome, Outcome::Holds, "{name}");
                } else {
                    assert!(matches!(outcome, Outcome::Broken(_)), "{name}: {outcome:?}");
                }
            });
        }
    });
}

#[test]
fn promises_about_the_shop_rules_are_all_decided() {
    decide_all("shop", "round3", "shop.ax");
}

#[test]
fn promises_about_the_fee_rules_are_all_decided() {
    decide_all("fees", "round1", "fees.ax");
}

#[test]
fn a_kept_promise_is_listed_and_adds_no_code() {
    let dir = project("kept", RULES, PROMISES);
    let (ok, text) = axiom(&dir, &["build"]);
    assert!(ok && text.contains("promise holds: refund_fits"), "{text}");
    let with = fs::read_to_string(dir.join("dist/contracts.js")).unwrap();
    fs::remove_file(dir.join("promises.ax")).unwrap();
    let (ok, text) = axiom(&dir, &["build"]);
    assert!(ok && !text.contains("promise holds"), "{text}");
    let without = fs::read_to_string(dir.join("dist/contracts.js")).unwrap();
    assert_eq!(with, without);
}

#[test]
fn a_promise_covers_inputs_a_rule_starts_to_accept() {
    let dir = project("widened", &new_tier_paid_back_too_much(), PROMISES);
    let (ok, _, error) = axiom_output(&dir, &["check", "--report", "report.json"]);
    assert!(!ok);
    let expected = "promises.ax:3: promise refund_fits is broken
  for price=0, qty=1, tier=3, days=0
  refund(0, 1, 3, 0) is 1
  goods(0, 1, 3) is 0
hint: ";
    assert!(error.contains(expected), "{error}");
    let report = fs::read_to_string(dir.join("report.json")).unwrap();
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    let error = &report["error"];
    assert_eq!(error["promise"], "refund_fits");
    assert_eq!(error["line"], 3);
    assert_eq!(error["inputs"]["tier"], 3);
    assert_eq!(error["answers"]["refund(0, 1, 3, 0)"], 1);

    // The example is real: the rule itself gives that answer.
    let project = axiom_project::load(dir.join("tenet.toml")).unwrap();
    let refund = |c: &&axiom_project::LinkedContract| c.contract.name == "refund";
    let refund = project.contracts.iter().find(refund).unwrap();
    let body = refund.contract.result_value().unwrap();
    let answer = axiom_verify::promise::evaluate(&refund.contract, body, &[0, 1, 3, 0]);
    assert_eq!(answer, Ok(1));
}

#[test]
fn a_broken_promise_fails_the_build_and_removes_old_code() {
    let dir = project("build", RULES, PROMISES);
    assert!(axiom(&dir, &["build"]).0);
    fs::write(dir.join("rules.ax"), new_tier_paid_back_too_much()).unwrap();
    let (ok, text) = axiom(&dir, &["build"]);
    assert!(
        !ok && text.contains("promise refund_fits is broken"),
        "{text}"
    );
    assert!(!dir.join("dist/contracts.js").exists());
    assert!(!axiom(&dir, &["dev", "--once"]).0);
}

#[test]
fn the_promises_given_hold_whatever_happens_to_the_file() {
    let bad = new_tier_paid_back_too_much();
    let dir = project("given", &bad, PROMISES);
    let against_main = || axiom(&dir, &["check", "--promises", ".main/promises.ax"]);
    for (what, promises) in [
        (
            "loosened",
            PROMISES.replace("goods(price, qty, tier)\n", "goods(price, qty, tier) + 1\n"),
        ),
        (
            "narrowed",
            PROMISES.replace("days)\n", "days)\n  need tier <= 2\n"),
        ),
        (
            "replaced",
            "from rules: goods\n\npromise other(p, q, t)\n  goods(p, q, t) <= 10000\n".to_string(),
        ),
    ] {
        fs::write(dir.join("promises.ax"), promises).unwrap();
        assert!(axiom(&dir, &["check"]).0, "{what}: its own file passes");
        let (ok, text) = against_main();
        assert!(
            !ok && text.contains(".main/promises.ax:3: promise refund_fits is broken"),
            "{what}: {text}"
        );
    }
    fs::remove_file(dir.join("promises.ax")).unwrap();
    assert!(axiom(&dir, &["check"]).0);
    assert!(!against_main().0);

    // A rule the promises name is gone, under any name.
    fs::write(
        dir.join("rules.ax"),
        RULES.replace("refund(price", "refund2(price"),
    )
    .unwrap();
    let (ok, text) = against_main();
    assert!(
        !ok && text.contains(".main/promises.ax:1: imported contract not found: refund"),
        "{text}"
    );

    fs::write(dir.join("rules.ax"), RULES).unwrap();
    assert!(against_main().0);
    fs::write(dir.join(".main/promises.ax"), "").unwrap();
    assert!(!against_main().0, "an empty file promises nothing");
    assert!(!axiom(&dir, &["check", "--promises", "none.ax"]).0);
}

#[test]
fn both_files_are_checked() {
    let own = PROMISES.replace("<= goods", "< goods");
    let dir = project("both", RULES, &own);
    let (ok, text) = axiom(&dir, &["check", "--promises", ".main/promises.ax"]);
    assert!(!ok && text.contains("promise holds: refund_fits"), "{text}");
    assert!(text.contains("promise refund_fits is broken"), "{text}");
}

#[test]
fn a_promise_that_says_nothing_is_refused() {
    // What is refused here does not depend on the rule: one that is proven fast.
    let quick = "goods(price, qty, tier)\n  need price <= 1000\n  need qty >= 1 and qty <= 10\n  need tier <= 2\n  always -> price * (qty + tier)\n";
    let promise =
        |inputs: &str, lines: &str| format!("from rules: goods\n\npromise p({inputs})\n{lines}\n");
    for (tag, source, expected) in [
        (
            "no-input",
            promise("a, b, c", "  need c >= 9\n  goods(a, b, c) <= 10"),
            "promises.ax:3: promise p covers no input",
        ),
        (
            "unused",
            promise("a, b, c, d", "  goods(a, b, c) <= d"),
            "promises.ax:3: promise p: its input `d` is not passed to any rule",
        ),
        (
            "no-rule",
            promise("a", "  a <= 5"),
            "promises.ax:3: promise p: it names no rule",
        ),
        (
            "number",
            promise("a, b, c", "  goods(a, b, c)"),
            "4 |   goods(a, b, c)\n",
        ),
        (
            "wraps",
            promise("a, b, c", "  goods(a, b, c) - 1 <= 10000"),
            "promises.ax:3: promise p has a `-` that goes below 0\n  for a=0, b=1, c=0\n",
        ),
        (
            "wrap-in-argument",
            promise("a, b, c, d", "  goods(a, b, c - d) <= 10000"),
            "promises.ax:3: promise p has a `-` that goes below 0",
        ),
        (
            "wrap-in-need",
            promise("a, b, c", "  need a * b >= 5000\n  goods(a, b, c) <= 1"),
            "p: `*` may go outside",
        ),
        (
            "minus-in-need",
            promise("a, b, c", "  need b - c <= 1\n  goods(a, b, c) <= 10000"),
            "promises.ax:3: promise p has a `-` that goes below 0",
        ),
        (
            "promise-of-promise",
            promise("a, b, c", "  goods(a, b, c) <= 10000")
                + "\npromise q(a, b, c)\n  p(a, b, c) is 1\n",
            "promises.ax:6: promise q: it uses `p`",
        ),
        (
            "rule",
            format!("{RULES}\n{PROMISES}"),
            "promises.ax: line 1: a promises file holds only",
        ),
        (
            "not-built",
            "from main/other: f\n\npromise p(a)\n  f(a) <= 1\n".to_string(),
            "main/other.ax: NOT CHECKED",
        ),
    ] {
        let dir = project(tag, quick, &source);
        if tag == "not-built" {
            fs::create_dir_all(dir.join("main")).unwrap();
            fs::write(dir.join("main/other.ax"), "f(a)\n  always -> 1\n").unwrap();
        }
        let (ok, text) = axiom(&dir, &["check"]);
        assert!(!ok && text.contains(expected), "{tag}: {text}");
        assert!(!text.contains("__"), "{tag}: {text}");
    }
}

#[test]
fn rules_with_records_lists_choices_signs_and_big_numbers() {
    let cases = [
        (
            "record",
            "type Bill\n  goods\n  tax\n\nquote(price, qty) -> Bill\n  need price <= 10000\n  need qty <= 100\n  goods:\n    always -> price * qty\n  tax:\n    always -> price * qty / 10\n",
            "from rules: quote\n\npromise p(price, qty)\n  quote(price, qty).tax * 10 <= quote(price, qty).goods\n",
            None,
        ),
        (
            "signed",
            "change(a) can be negative\n  need a >= -100 and a <= 100\n  always -> a - 5\n",
            "from rules: change\n\npromise p(a) can be negative\n  change(a) >= -104\n",
            Some("for a=-100\n  change(-100) is -105\n"),
        ),
        (
            "big",
            "pay(a) with big numbers\n  need a <= 1000000000000\n  always -> a * 3\n",
            "from rules: pay\n\npromise p(a) with big numbers\n  pay(a) < 15000000000\n",
            Some("for a=5000000000\n  pay(5000000000) is 15000000000\n"),
        ),
        (
            "fixed-list",
            "total(prices[3])\n  need prices <= 100\n  always -> sum(prices)\n",
            "from rules: total\n\npromise p(prices[3])\n  total(prices) <= 299\n",
            Some("total("),
        ),
    ];
    for (tag, rules, promises, broken) in cases {
        let (ok, text) = checked(tag, rules, promises);
        match broken {
            None => assert!(ok && text.contains("promise holds: p"), "{tag}: {text}"),
            Some(example) => assert!(!ok && text.contains(example), "{tag}: {text}"),
        }
    }
}

/// The rule's comparisons would be read with the promise's sign, so a rule
/// that turns negative must not slip past a promise written before.
#[test]
fn a_rule_and_its_promise_agree_on_negative_numbers() {
    let low = "refund(x) can be negative\n  need x >= 0\n  need x <= 10\n  always -> x - 20\n";
    let promise = "from rules: refund\n\npromise p(a)\n  refund(a) >= 1\n";
    let (ok, text) = checked("turned-negative", low, promise);
    assert!(!ok && text.contains("refund can be negative"), "{text}");
    let signed = promise.replace("p(a)", "p(a) can be negative");
    let (ok, text) = checked("both-negative", low, &signed);
    assert!(!ok && text.contains("refund(0) is -20"), "{text}");
    let big = "refund(x)\n  need x <= 10\n  always -> 3000000000 + x\n";
    let (ok, text) = checked("not-negative", big, &signed);
    assert!(!ok && text.contains("refund cannot be negative"), "{text}");
}

/// What a rule needs of `a - b` must not hide the inputs where it is below 0.
#[test]
fn a_minus_in_an_input_is_checked_where_the_rule_would_refuse_it() {
    let rules = "discount(price)\n  need price <= 1000\n  price is 500 -> 501\n  else -> 0\n\npay(x)\n  need x <= 1000\n  always -> x\n";
    let promise =
        "from rules: pay, discount\n\npromise p(price)\n  pay(price - discount(price)) <= price\n";
    let (ok, text) = checked("minus-in-input", rules, promise);
    assert!(
        !ok && text.contains("goes below 0\n  for price=500\n  discount(500) is 501"),
        "{text}"
    );
    let (ok, text) = checked("minus-fits", &rules.replace("501", "500"), promise);
    assert!(ok && text.contains("promise holds: p"), "{text}");
}

#[test]
fn rules_that_repeat_are_refused_not_skipped() {
    let rules = "grow(start, years)\n  need start <= 1000\n  need years <= 10\n  value = start\n  repeat years: value + 1\n  promise answer <= 2000\n";
    let promises = "from rules: grow\n\npromise p(start, years)\n  grow(start, years) >= start\n";
    let (ok, text) = checked("repeat", rules, promises);
    assert!(!ok && !text.contains("promise holds"), "{text}");
}

#[test]
fn a_rule_file_named_promises_still_works() {
    let config = CONFIG.replace("rules.ax", "promises.ax");
    let dir = temp_project(
        "promises-rule-file",
        &[("tenet.toml", &config), ("promises.ax", RULES)],
    );
    let (ok, text) = axiom(&dir, &["check"]);
    assert!(ok, "{text}");
}

#[test]
fn checking_the_file_alone_says_where_to_check_it() {
    let dir = project("alone", RULES, PROMISES);
    let (ok, text) = axiom(&dir, &["check", "promises.ax"]);
    assert!(!ok && text.contains("run `tenet check` in"), "{text}");
}
