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
                let outcome = check(&promise.contract, &promise.parts, 60_000).unwrap();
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

/// Which promises of `text`, what `tenet check` printed, hold, are broken, or
/// have another problem.
fn sorted(text: &str) -> [Vec<&str>; 3] {
    let mut found = [Vec::new(), Vec::new(), Vec::new()];
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("promise holds: ") {
            found[0].push(name);
        } else if let Some((_, rest)) = line.split_once(": promise ") {
            let name = rest.split([' ', ':']).next().unwrap();
            found[if rest.ends_with("is broken") { 1 } else { 2 }].push(name);
        }
    }
    found
}

const REPEATS: &str = "\
grow(money, rate, years)
  need money <= 1000000
  need rate <= 20
  need years <= 30
  start -> money
  repeat years
  value + value * rate / 100 > 100000000 -> 100000000
  else -> value + value * rate / 100
  promise answer >= money
  promise answer <= 100000000

tri(n)
  need n <= 1000
  n is 0 -> 0
  else -> tri(n - 1) + n
  promise answer <= n * 1000
  promise answer <= 1000000

late(money, days)
  need money <= 1000
  need days <= 9
  start -> money
  repeat days
  else -> min(value + days, 2000)
  promise answer <= 2000
";

#[test]
fn promises_cover_rules_that_repeat_or_call_themselves() {
    let promises = "from rules: grow as g, tri, late

promise never_less(m, r, y)
  g(m, r, y) >= m

promise more_each_year(m, r, y)
  need y <= 29
  g(m, r, y) <= g(m, r, y + 1)

promise next_tri(n)
  need n <= 999
  tri(n + 1) is tri(n) + n + 1

promise same_input(m, r, y, z)
  need y is z
  g(m, r, y) is g(m, r, z)

promise inner_first(m, r)
  now = g(m, r, 0)
  now is m and g(now, r, 1) >= m

promise wrong_flat(m, r, y)
  need m <= 1000000
  g(m, r, y) <= m + 500000

promise wrong_tri(n)
  tri(n) is not 5050

# Its step reads the count: 1 more day changes every step.
promise wrong_late(m, d)
  need m <= 1000
  need d <= 8
  late(m, d + 1) <= late(m, d) + d + 1

promise below_zero(m, r, y, z)
  g(m, r, y - z) >= m

promise too_far(m, r, y, z)
  need y <= z
  g(m, r, y) <= g(m, r, z)
";
    let (ok, text) = checked("repeat", REPEATS, promises);
    let [holds, broken, other] = sorted(&text);
    let expected = [
        "never_less",
        "more_each_year",
        "next_tri",
        "same_input",
        "inner_first",
    ];
    assert_eq!(holds, expected, "{text}");
    assert_eq!(broken, ["wrong_flat", "wrong_tri", "wrong_late"], "{text}");
    assert_eq!(other, ["below_zero", "too_far"], "{text}");
    assert!(
        !ok && text.contains("  for n=100\n  tri(100) is 5050\n"),
        "{text}"
    );
    assert!(text.contains("compare `n` with `n + 1`"), "{text}");
}

const LISTS: &str = "\
fee(a)
  need a <= 4000
  else -> a / 10

cart(prices[n], tier)
  need prices <= 1000
  need n <= 20
  need tier <= 2
  total = sum(prices)
  total >= 10000 -> total - total * tier / 100
  else -> total

best(prices[n])
  need prices <= 1000
  need n >= 1
  need n <= 30
  else -> max(prices)

fees(prices[n])
  need n <= 50
  need prices <= 4000
  else -> sum(min(fee(prices), 500))

order(prices[n], qty[n])
  need n <= 50
  need prices <= 4000
  need qty <= 10
  else -> sum(prices * qty)

shares(w[n], total)
  need n >= 1
  need n <= 10
  need w >= 1 and w <= 100
  need total <= 1000
  else -> total * w / sum(w)
";

#[test]
fn promises_cover_lists_of_any_length() {
    let promises = "from rules: cart, best, fees, order as o

promise higher_tier(prices[n], low, high)
  need low <= high
  cart(prices, high) <= cart(prices, low)

promise at_most_total(prices[n], tier)
  cart(prices, tier) <= sum(prices)

# Item by item: neither total alone says so.
promise fees_small(prices[n])
  fees(prices) <= sum(prices)

promise ten_each(a[n], q[n])
  o(a, q) <= sum(a) * 10

promise best_in_cart(prices[n])
  best(prices) <= cart(prices, 0)

promise not_above_best(prices[n])
  sum(prices) <= count(prices) * best(prices)

promise wrong_best(prices[n])
  best(prices) < 777

promise wrong_nine(a[n], q[n])
  o(a, q) <= sum(a) * 9

promise below_zero(a[n], b[n])
  sum(a - b) <= 100000 and o(a, b) >= 0
";
    let (ok, text) = checked("lists", LISTS, promises);
    let [holds, broken, other] = sorted(&text);
    let expected = [
        "higher_tier",
        "at_most_total",
        "fees_small",
        "ten_each",
        "best_in_cart",
        "not_above_best",
    ];
    assert_eq!(holds, expected, "{text}");
    assert_eq!(broken, ["wrong_best", "wrong_nine"], "{text}");
    assert_eq!(other, ["below_zero"], "{text}");
    assert!(
        !ok && text.contains("  for prices=[777]\n  best(prices) is 777\n"),
        "{text}"
    );
    assert!(text.contains("  for a=[1], q=[10]\n"), "{text}");
}

#[test]
fn a_promise_over_lists_covers_what_the_rules_start_to_accept() {
    let promises = "from rules: cart\n\npromise small(prices[n], tier)\n  cart(prices, tier) <= 20000 and cart(prices, tier) <= sum(prices)\n";
    let changes = [
        ("", ""),
        (
            "prices <= 1000\n  need n <= 20",
            "prices <= 1001\n  need n <= 20",
        ),
        (
            "prices <= 1000\n  need n <= 20",
            "prices <= 1000\n  need n <= 21",
        ),
        (
            "tier <= 2\n  total = sum(prices)",
            "tier <= 3\n  total = sum(prices)\n  tier is 3 -> total + 1",
        ),
    ];
    for (index, (from, to)) in changes.into_iter().enumerate() {
        let rules = LISTS.replace(from, if from.is_empty() { from } else { to });
        let (ok, text) = checked(&format!("list-wider-{index}"), &rules, promises);
        assert_eq!(ok, index == 0, "{text}");
        assert_eq!(text.contains("is broken"), index > 0, "{text}");
    }
}

#[test]
fn promises_cover_decimals_and_negative_and_big_lists() {
    let rules = "\
tax(price, rate) with 2 decimals
  need price <= 10000
  need rate <= 20
  else -> price * rate / 100

debt(a[n], cap) can be negative
  need a >= -100 and a <= 100
  need cap <= 50 and cap >= -50
  need n <= 9
  sum(a) > cap -> cap
  else -> sum(a)

huge(a[n]) with big numbers
  need a <= 1000000000000
  need n <= 1000
  else -> sum(a)
";
    let promises = "from rules: tax, debt, huge

promise tax_fits(p, r) with 2 decimals
  tax(p, r) <= p

promise wrong_tax(p) with 2 decimals
  tax(p, 10) <= 100.25

promise capped(a[n], c) can be negative
  debt(a, c) <= c

promise wrong_debt(a[n], c) can be negative
  debt(a, c) > -555

promise huge_fits(a[n]) with big numbers
  huge(a) <= 1000000000000000

promise wrong_huge(a[n]) with big numbers
  huge(a) <= 5000000000000
";
    let (ok, text) = checked("numbers", rules, promises);
    let [holds, broken, other] = sorted(&text);
    assert_eq!(holds, ["tax_fits", "capped", "huge_fits"], "{text}");
    assert_eq!(broken, ["wrong_tax", "wrong_debt", "wrong_huge"], "{text}");
    assert!(!ok && other.is_empty(), "{text}");
    assert!(text.contains("tax(1002.60, 10.00) is 100.26"), "{text}");
}

#[test]
fn a_count_below_zero_repeats_nothing() {
    let rules = "\
counter(years) can be negative
  need years >= -5
  need years <= 10
  start -> 0
  repeat years
  value >= 100 -> 100
  else -> value + 1
  promise answer >= 0
  promise answer <= 100
";
    let promises = "from rules: counter

promise at_least_one(years) can be negative
  need years is not 0
  counter(years) >= 1

promise none_below_zero(years) can be negative
  need years <= 0
  counter(years) is 0

promise one_more(years) can be negative
  need years >= 0
  need years <= 9
  counter(years + 1) <= counter(years) + 1

promise always_more(years) can be negative
  need years <= 9
  counter(years + 1) > counter(years)
";
    let (_, text) = checked("below-zero", rules, promises);
    let [holds, broken, other] = sorted(&text);
    assert_eq!(holds, ["none_below_zero", "one_more"], "{text}");
    assert_eq!(broken, ["at_least_one", "always_more"], "{text}");
    assert!(other.is_empty(), "{text}");
}

#[test]
fn a_promise_covers_the_numbers_a_list_rule_uses_on_each_item() {
    let rules = "\
cart(prices[n], rate)
  need n <= 10
  need prices <= 100
  need rate <= 3
  else -> sum(prices * rate)
";
    let promises = "from rules: cart

promise three_times(x[n], r)
  cart(x, r) <= sum(x) * 3

promise next_rate(x[n], r)
  cart(x, r) <= cart(x, r + 1)
";
    let (ok, text) = checked("item-number", rules, promises);
    assert!(ok, "{text}");
    // The rule starts to accept rate 4, and the promise covers it.
    let (_, text) = checked(
        "item-number-wider",
        &rules.replace("rate <= 3", "rate <= 4"),
        promises,
    );
    assert_eq!(sorted(&text)[1], ["three_times"], "{text}");
    // A limit through another input, and named values for numbers.
    let (ok, text) = checked(
        "item-number-through",
        "\
type Tier = basic | silver | gold

type Pay = \"gold (card\" | \"cash, only\"

paid(prices[n], p: Pay)
  need n <= 10
  need prices <= 100
  p is \"gold (card\" -> sum(prices)
  else -> sum(prices) * 2

type Deal
  rate
  cap

cart(prices[n], rate, cap)
  need n <= 10
  need prices <= 100
  need rate <= cap
  need cap <= 3
  else -> sum(prices * rate)

tiered(prices[n], tier: Tier)
  need n <= 10
  need prices <= 100
  need tier is not basic or prices <= 50
  tier is gold -> sum(prices)
  else -> sum(prices) * 2
",
        "from rules: cart, tiered, paid, Tier, Deal, Pay

promise quoted(x[n])
  paid(x, \"gold (card\") <= sum(x) and paid(x, \"cash, only\") is sum(x) * 2

promise through(x[n], r, c)
  cart(x, r, c) <= sum(x) * 3

promise named(x[n], a)
  need a <= 1
  one = a + 1
  two = one
  cart(x, two, 3) <= sum(x) * 2

promise fields(x[n], d: Deal)
  cart(x, d.rate, d.cap) <= sum(x) * 3

promise of_gold(x[n])
  tiered(x, gold) <= sum(x)

promise of_basic(x[n])
  tiered(x, basic) <= 2000
",
    );
    assert!(ok, "{text}");
    // Written out, the last value would have 2^40 parts.
    let doubled: String = (1..40)
        .map(|k| format!("  v{k} = v{0} + v{0}\n", k - 1))
        .collect();
    let (ok, text) = checked(
        "item-number-doubled",
        rules,
        &format!(
            "from rules: cart\n\npromise p(x[n], a)\n  need a <= 0\n  v0 = a\n{doubled}  cart(x, v39) <= sum(x) * 3\n"
        ),
    );
    assert!(!ok && text.contains("may go outside"), "{text}");
    let (ok, text) = checked(
        "item-number-shown",
        rules,
        "from rules: cart\n\npromise p(x[n], r)\n  cart(x, r) <= sum(x * 100000000)\n",
    );
    let (_, error) = text.split_once("error: ").unwrap();
    assert!(!ok && !error.contains("__"), "{text}");
}

#[test]
fn promises_cover_list_rules_that_take_a_type() {
    let rules = "\
type Size = small | large

type Color = red | green | blue

type Order
  price
  size: Size

total(p[n], size: Size)
  need n <= 5
  need p <= 10
  size is large -> sum(p) + 1
  else -> sum(p)

cost(s: Size, k)
  need k <= 4
  s is large -> k
  else -> 1

many(s[n]: Size, k)
  need n <= 5
  need k <= 4
  else -> sum(min(cost(s, k), 4))

kind(p[n])
  need n <= 5
  need p <= 10
  sum(p) >= 20 -> large
  else -> small

rec(p[n], o: Order)
  need n <= 5
  need p <= 10
  need o.price <= 10
  else -> sum(p) + o.price
";
    let promises = "from rules: total, cost, many, kind, Size

promise by_size(x[n], s: Size)
  total(x, s) <= sum(x) + 1

promise large_adds_one(x[n])
  total(x, large) is sum(x) + 1

promise cost_fits(s: Size, k)
  cost(s, k) <= 4

promise many_fit(x[n]: Size, k)
  many(x, k) <= 20

promise large_from_20(x[n])
  need sum(x) >= 20
  kind(x) is large

promise wrong_size(x[n], s: Size)
  total(x, s) <= sum(x)

promise wrong_many(x[n]: Size, k)
  many(x, k) <= 19
";
    let (_, text) = checked("types", rules, promises);
    let [holds, broken, other] = sorted(&text);
    let expected = [
        "by_size",
        "large_adds_one",
        "cost_fits",
        "many_fit",
        "large_from_20",
    ];
    assert_eq!(holds, expected, "{text}");
    assert_eq!(broken, ["wrong_size", "wrong_many"], "{text}");
    assert!(other.is_empty(), "{text}");
    for (promise, expected) in [
        (
            "from rules: total, Color\n\npromise p(x[n], s: Color)\n  total(x, s) <= 99\n",
            "`total` takes a `Size` as input 1, got a `Color`",
        ),
        (
            "from rules: rec, Order\n\npromise p(x[n], o: Order)\n  rec(x, o) <= 60\n",
            "`rec` takes a list and a record",
        ),
    ] {
        let (ok, text) = checked("types-refused", rules, promise);
        assert!(!ok && text.contains(expected), "{expected}\n{text}");
    }
}

#[test]
fn a_promise_that_cannot_be_read_says_what_to_write() {
    let rules = format!("{LISTS}\n{REPEATS}");
    for (promise, expected) in [
        (
            "from rules: shares\n\npromise p(w[n], t)\n  shares(w, t) <= t\n",
            "line 4: `shares` answers a list; put a `promise` line in `shares` itself",
        ),
        (
            "from rules: best\n\npromise p(w[n])\n  w <= best(w)\n",
            "it is about each item of a list; compare one number, like `max(prices) <= 100`",
        ),
        (
            "from rules: best\n\npromise p(w[n])\n  need n >= 1\n  n = 0\n  best(w) <= n\n",
            "line 5: `n` is the length of the lists",
        ),
        (
            "from rules: best\n\npromise p(w[n], a)\n  best(a) <= sum(w)\n",
            "line 4: `best` takes a whole list for `prices`",
        ),
        (
            "from rules: grow\n\npromise p(m)\n  grow(m) >= m\n",
            "promise p: grow takes 3 inputs, not 1",
        ),
        (
            "from rules: tri\n\npromise p(w[n])\n  need n <= 10\n  sum(min(tri(w), 9)) <= 90\n",
            "`tri` repeats, so a promise cannot use it on each item of a list",
        ),
        (
            "from rules: best\n\npromise p(w[n])\n  need n >= 31\n  best(w) <= 1000\n",
            "p: no input meets every `need` line",
        ),
    ] {
        let (ok, text) = checked("unread", &rules, promise);
        assert!(!ok && text.contains(expected), "{expected}\n{text}");
    }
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
fn checking_the_file_alone_checks_the_project() {
    let dir = project("alone", RULES, PROMISES);
    let (ok, text) = axiom(&dir, &["check", "promises.ax"]);
    assert!(ok && text.contains("promise holds: "), "{text}");
}
