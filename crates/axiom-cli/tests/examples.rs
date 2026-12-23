//! `example` lines: a right one passes and a wrong one fails `check`, `build`
//! and `dev`, for every kind of rule.

use crate::support;
use support::{axiom, temp_project};

const TOML: &str = "[project]\nentry = \"rules.ax\"\n";

fn project(tag: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    let files = [files, &[("synthetix.toml", TOML)]].concat();
    temp_project(&format!("examples-{tag}"), &files)
}

/// `tenet check` on a project whose only rule file is `rules`.
fn check(tag: &str, rules: &str) -> (bool, String) {
    axiom(&project(tag, &[("rules.ax", rules)]), &["check"])
}

/// `rule` with the `right` example passes; with the `wrong` one it fails and
/// says what the rule answers.
fn right_and_wrong(tag: &str, rule: &str, right: &str, wrong: &str, answers: &str) {
    let (ok, text) = check(tag, &format!("{rule}  {right}\n"));
    assert!(ok, "{right}: {text}");
    let (ok, text) = check(tag, &format!("{rule}  {wrong}\n"));
    let message = format!("{wrong}, but the rule answers {answers}\n");
    assert!(!ok && text.contains(&message), "{wrong}: {text}");
}

const FEE: &str = "fee(total)\n  need total <= 1000000\n  total >= 50000 -> 0\n  else -> 3000\n";

#[test]
fn plain_decimal_negative_and_big_number_rules() {
    right_and_wrong(
        "plain",
        FEE,
        "example fee(50000) is 0",
        "example fee(49999) is 0",
        "3000",
    );
    right_and_wrong(
        "decimals",
        "tax(price) with 2 decimals\n  need price <= 1000\n  always -> price + 0.50\n",
        "example tax(12) is 12.5",
        "example tax(12.00) is 12.05",
        "12.50",
    );
    right_and_wrong(
        "negative",
        "change(now, before) can be negative\n  need now <= 100 and now >= -100\n  \
         need before <= 100 and before >= -100\n  always -> now - before\n",
        "example change(-5, 3) is -8",
        "example change(3, -5) is -8",
        "8",
    );
    right_and_wrong(
        "big",
        "cost(price) with big numbers\n  need price <= 1000000000000\n  always -> price * 10\n",
        "example cost(500000000000) is 5000000000000",
        "example cost(500000000000) is 5",
        "5000000000000",
    );
}

#[test]
fn text_choice_and_yes_no_rules() {
    right_and_wrong(
        "text",
        "grade(score)\n  need score <= 100\n  score >= 90 -> \"Gold\"\n  else -> \"None\"\n",
        "example grade(95) is \"Gold\"",
        "example grade(5) is \"Gold\"",
        "\"None\"",
    );
    right_and_wrong(
        "choice",
        "type Size = small | large\ntype Speed = slow | fast\n\nship(size: Size)\n  match size\n    \
         small -> slow\n    large -> fast\n",
        "example ship(large) is fast",
        "example ship(small) is fast",
        "slow",
    );
    right_and_wrong(
        "quoted-choice",
        "type Grade = \"A\" | \"B\"\n\npay(grade: Grade)\n  match grade\n    \"A\" -> 2\n    \"B\" -> 1\n",
        "example pay(\"B\") is 1",
        "example pay(\"A\") is 1",
        "2",
    );
    right_and_wrong(
        "yes-no",
        "member(joined)\n  need joined <= 1\n  joined is 1 -> 1\n  else -> 0\n",
        "example member(yes) is true",
        "example member(false) is yes",
        "0",
    );
}

#[test]
fn record_and_fixed_list_rules() {
    right_and_wrong(
        "record-input",
        "type Order\n  price\n  quantity\n\ntotal(order: Order)\n  need order.price <= 100\n  \
         need order.quantity <= 100\n  always -> order.price * order.quantity\n",
        "example total(5, 3) is 15",
        "example total(5, 3) is 8",
        "15",
    );
    right_and_wrong(
        "record-answer",
        "type Bill\n  goods\n  total\n\nquote(price, count) -> Bill\n  need price <= 10000\n  \
         need count <= 10\n  goods:\n    always -> price * count\n  total:\n    always -> price * count + 1\n",
        "example quote(5000, 2).goods is 10000",
        "example quote(5000, 2).total is 10000",
        "10001",
    );
    right_and_wrong(
        "fixed",
        "add(prices[3])\n  need prices <= 100\n  always -> sum(prices)\n",
        "example add([1, 2, 3]) is 6",
        "example add(1, 2, 3) is 7",
        "6",
    );
}

#[test]
fn any_length_repeat_and_self_calling_rules() {
    right_and_wrong(
        "list",
        "cart(prices[n], fee)\n  need n <= 100\n  need prices <= 1000\n  need fee <= 10\n  \
         always -> sum(prices) + fee\n",
        "example cart([1, 2, 3], 4) is 10",
        "example cart([], 4) is 10",
        "4",
    );
    right_and_wrong(
        "list-answer",
        "double(prices[n])\n  need n <= 100\n  need prices <= 1000\n  always -> prices * 2\n",
        "example double([1, 2]) is [2, 4]",
        "example double([1, 2]) is [2, 5]",
        "[2, 4]",
    );
    right_and_wrong(
        "repeat",
        "grow(start, months)\n  need start <= 1000\n  need months <= 12\n  start -> start\n  \
         repeat months\n  value <= 100000 -> value + 10\n  else -> value\n  promise answer <= 100010\n",
        "example grow(100, 3) is 130",
        "example grow(100, 3) is 100",
        "130",
    );
    right_and_wrong(
        "self",
        "down(n)\n  need n <= 5\n  n is 0 -> 0\n  else -> down(n - 1) + 2\n  promise answer is n * 2\n  promise answer <= 10\n",
        "example down(3) is 6",
        "example down(3) is 3",
        "6",
    );
}

#[test]
fn every_wrong_example_is_reported_with_its_file_and_line() {
    let fees = format!("{FEE}  example fee(50000) is 1\n");
    let rules = "from fees: fee\n\npay(total)\n  need total <= 100\n  always -> total + fee(total)\n  \
                 example pay(1) is 1\n  example pay(200) is 1\n  example pay(1, 2) is 1\n  \
                 example pay(1) is \"one\"\n  example pay(1) is 3001\n";
    let dir = project("many", &[("rules.ax", rules), ("fees.ax", &fees)]);
    let (ok, text) = axiom(&dir, &["check", "--report", "check.json"]);
    assert!(!ok);
    for line in [
        "fees.ax: line 5: example fee(50000) is 1, but the rule answers 0\n",
        "rules.ax: line 6: example pay(1) is 1, but the rule answers 3001\n",
        "rules.ax: line 7: example pay(200): the rule does not accept these inputs (see its `need` lines)\n",
        "rules.ax: line 8: example pay(1, 2): pay expects 1 inputs, got 2\n",
        "rules.ax: line 9: example pay(1): cannot read the answer `\"one\"`: ",
    ] {
        assert!(text.contains(line), "{line}{text}");
    }
    assert!(!text.contains("line 10"), "{text}");
    let report = std::fs::read_to_string(dir.join("check.json")).unwrap();
    assert!(report.contains("\"line\":5"), "{report}");
    assert!(report.contains("fees.ax\""), "{report}");
}

#[test]
fn a_line_that_is_not_an_example_of_its_rule_is_a_parse_error() {
    for (tag, line, shown) in [
        ("name", "  example other(1) is 0", "under `fee`"),
        ("form", "  example fee(1) is 1 + 2", "is not a value"),
    ] {
        let (ok, text) = check(tag, &format!("{FEE}{line}\n"));
        assert!(
            !ok && text.contains("line 5: ") && text.contains(shown),
            "{text}"
        );
        assert!(text.contains(&format!("5 | {line}")), "{text}");
    }
    let page = format!("{FEE}\npage Main\n  example fee(1) is 0\n");
    let (ok, text) = check("page", &page);
    assert!(!ok && text.contains("inside the rule it tests"), "{text}");
    let value =
        "f(x)\n  need x <= 5\n  example = x + 1\n  always -> example\n  example f(1) is 2\n";
    let (ok, text) = check("value", value);
    assert!(ok, "{text}");
}

#[test]
fn a_wrong_example_removes_the_built_files() {
    let dir = project("dist", &[("rules.ax", FEE)]);
    let (ok, text) = axiom(&dir, &["build", "--emit", "js"]);
    assert!(ok, "{text}");
    std::fs::write(
        dir.join("rules.ax"),
        format!("{FEE}  example fee(1) is 0\n"),
    )
    .unwrap();
    for args in [&["build"][..], &["dev", "--once"]] {
        let (ok, text) = axiom(&dir, args);
        assert!(!ok && text.contains("but the rule answers 3000"), "{text}");
    }
    for name in ["app.wasm", "app.js", "contracts.js", "index.html"] {
        assert!(!dir.join("dist").join(name).exists(), "{name}");
    }
}

#[test]
fn single_file_check_and_build_check_them_and_run_and_diff_do_not() {
    let right = format!("{FEE}  example fee(50000) is 0\n");
    let wrong = format!("{FEE}  example fee(50000) is 1\n");
    let dir = temp_project(
        "examples-single",
        &[("right.ax", &right), ("wrong.ax", &wrong), ("none.ax", FEE)],
    );
    for command in ["check", "build"] {
        let (ok, text) = axiom(&dir, &[command, "right.ax"]);
        assert!(ok, "{text}");
        let (ok, text) = axiom(&dir, &[command, "wrong.ax"]);
        let message = "wrong.ax: line 5: example fee(50000) is 1, but the rule answers 0";
        assert!(!ok && text.contains(message), "{text}");
    }
    assert!(!dir.join("wrong.wasm").exists());
    let (ok, text) = axiom(&dir, &["run", "wrong.ax", "--", "50000"]);
    assert!(ok && text.contains("result: 0\n"), "{text}");
    let (ok, text) = axiom(&dir, &["diff", "none.ax", "wrong.ax"]);
    assert!(ok && text == "unchanged: fee\n", "{text}");
}

#[test]
fn yes_is_one_in_a_rule_with_decimals() {
    right_and_wrong(
        "yes-decimals",
        "pay(price, vip) with 2 decimals\n  need price <= 100\n  need vip <= 1\n  \
         vip >= 1 -> price * 0.9\n  else -> price\n",
        "example pay(10, yes) is 9",
        "example pay(10, yes) is 10",
        "9.00",
    );
}

#[test]
fn an_example_with_too_many_steps_is_an_error_not_a_hang() {
    let grow = |months: &str| {
        format!(
            "grow(start, months) with big numbers\n  need start <= 1000\n  \
             need months <= 1000000000000\n  start -> start\n  repeat months\n  \
             value <= 100000 -> value + 10\n  else -> value\n  promise answer <= 100010\n  \
             example grow(100, {months}) is 130\n"
        )
    };
    let (ok, text) = check("few-steps", &grow("3"));
    assert!(ok, "{text}");
    let (ok, text) = check("many-steps", &grow("1000000000000"));
    assert!(
        !ok && text.contains("line 9: ") && text.contains("at most 1000000 times"),
        "{text}"
    );
}
