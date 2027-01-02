//! `tenet prove`: policies about TypeScript functions, proven or broken.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::support::{axiom, axiom_output, temp_project};

const PAY: &str = include_str!("prove/pay.ts");
const POLICIES: &str = include_str!("prove/pay.policy.ts");

/// Runs `tenet prove p.policy.ts` on policies about `code.ts`.
fn prove(tag: &str, code: &str, policies: &str) -> (bool, String) {
    let dir = temp_project(
        &format!("prove-{tag}"),
        &[("code.ts", code), ("p.policy.ts", policies)],
    );
    axiom(&dir, &["prove", "p.policy.ts"])
}

/// [`prove`] for one function `f(a, b)` with `body`, and the policy `claim`.
fn claim(tag: &str, body: &str, claim: &str) -> (bool, String) {
    prove(
        tag,
        &format!("export function f(a: number, b: number): number {{\n  {body}\n}}\n"),
        &format!(
            "import {{ f }} from \"./code.ts\";\nexport function p(a: number, b: number): boolean {{ return {claim}; }}\n"
        ),
    )
}

#[test]
fn payroll_keeps_its_policies() {
    let dir = temp_project(
        "prove-payroll",
        &[("pay.ts", PAY), ("pay.policy.ts", POLICIES)],
    );
    let (ok, out) = axiom(&dir, &["prove", "pay.policy.ts"]);
    assert!(ok, "{out}");
    assert_eq!(
        out,
        "holds: at_most_half\nholds: tax_grows_slowly\nholds: adds_up\n"
    );
}

/// One small mistake at a time in payroll, each of which breaks a policy.
const MISTAKES: &[(&str, &str)] = &[
    ("pay - 8800000", "pay - 8799999"),
    ("pay - 4750000", "pay - 4749999"),
    ("pay - 2000000", "pay - 1999999"),
    ("pay * 12", "pay * 11"),
    ("(pay * 12) / 100", "(pay * 12) / 101"),
    ("Math.floor(pay / 20)", "Math.floor(pay / 21)"),
    (
        "Math.min(Math.floor(pay / 5), pay - 8800000)",
        "Math.floor(pay / 5)",
    ),
    (
        "Math.min(Math.floor(pay / 20), pay - 2000000)",
        "Math.floor(pay / 20)",
    ),
    (
        "half = Math.floor(gross(hours, night, wage) / 2)",
        "half = Math.ceil(gross(hours, night, wage) / 2)",
    ),
    ("Math.min(advance, half, room)", "Math.min(advance, half)"),
    (
        "half - insurance(hours, night, wage) - tax(hours, night, wage)",
        "half - insurance(hours, night, wage)",
    ),
    (
        "gross(hours, night, wage) - deductions",
        "gross(hours, night, wage) + deductions",
    ),
];

#[test]
fn every_mistake_in_payroll_is_shown_with_an_input_that_node_agrees_on() {
    std::thread::scope(|scope| {
        for (index, (from, to)) in MISTAKES.iter().enumerate() {
            scope.spawn(move || mistake(index, from, to));
        }
    });
}

fn mistake(index: usize, from: &str, to: &str) {
    assert_eq!(PAY.matches(from).count(), 1, "{from}");
    let pay = PAY.replace(from, to);
    let dir = temp_project(
        &format!("prove-mistake-{index}"),
        &[("pay.ts", &pay), ("pay.policy.ts", POLICIES)],
    );
    let (ok, out, _) = axiom_output(&dir, &["prove", "pay.policy.ts", "--json"]);
    assert!(!ok, "{from} -> {to}: {out}");
    let report: serde_json::Value = serde_json::from_str(&out).unwrap();
    let broken: Vec<_> = (report["policies"].as_array().unwrap().iter())
        .filter(|policy| policy["result"] == "is broken")
        .collect();
    assert!(!broken.is_empty(), "{from} -> {to}: {out}");

    // Node runs the same code without its types.
    let plain = |text: &str| {
        [": number", ": boolean", ": void"]
            .iter()
            .fold(text.replace("./pay.ts", "./pay.mjs"), |text, ty| {
                text.replace(ty, "")
            })
    };
    fs::write(dir.join("pay.mjs"), plain(&pay)).unwrap();
    let names = "const names = (f) => f.toString().match(/\\(([^)]*)\\)/)[1].match(/\\w+/g);";
    let calls: String = broken
        .iter()
        .map(|policy| {
            format!(
                "{{ const f = {name}, x = {inputs}; console.log(f(...names(f).map((n) => x[n]))); }}\n",
                name = policy["policy"].as_str().unwrap(),
                inputs = policy["inputs"]
            )
        })
        .collect();
    fs::write(
        dir.join("run.mjs"),
        format!("{}\n{names}\n{calls}", plain(POLICIES)),
    )
    .unwrap();
    let node = Command::new("node")
        .arg(dir.join("run.mjs"))
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&node.stdout),
        "false\n".repeat(broken.len()),
        "{from} -> {to}: {out}\n{}",
        String::from_utf8_lossy(&node.stderr)
    );
}

#[test]
fn a_broken_policy_shows_what_the_code_answers() {
    let (ok, out) = prove(
        "shown",
        "export function gross(hours: number, wage: number): number {\n\
         \x20 if (!Number.isInteger(hours) || hours < 0 || hours > 300) throw new RangeError(\"hours\");\n\
         \x20 if (!Number.isInteger(wage) || wage < 10000 || wage > 100000) throw new RangeError(\"wage\");\n\
         \x20 return hours * wage;\n}\n\
         export function deductions(hours: number, wage: number, advance: number): number {\n\
         \x20 if (!Number.isInteger(advance) || advance < 0 || advance > 3000000) throw new RangeError(\"advance\");\n\
         \x20 return Math.floor((gross(hours, wage) * 9) / 100) + advance;\n}\n",
        "import { deductions, gross } from \"./code.ts\";\n\n\
         export function at_most_half(hours: number, wage: number, advance: number): boolean {\n\
         \x20 return deductions(hours, wage, advance) <= Math.floor(gross(hours, wage) / 2);\n}\n\
         // One hour more is past the limit for 300 hours, which the code refuses.\n\
         export const more_hours = (hours: number, wage: number): boolean => gross(hours + 1, wage) > gross(hours, wage);\n",
    );
    assert!(!ok);
    assert_eq!(
        out,
        "holds: more_hours\n\
         error: p.policy.ts:3: policy at_most_half is broken\n\
         \x20 for hours = 0, wage = 10000, advance = 1\n\
         \x20 deductions(0, 10000, 1) is 1\n\
         \x20 gross(0, 10000) is 0\n\
         \x20 change the code the policy calls, not the policy\n"
    );
}

#[test]
fn what_is_not_read_is_refused_with_its_line() {
    // Each body puts what is refused on line 2 of code.ts.
    let bodies = [
        ("let c = a; c = b; return c;", "changing a variable"),
        ("let c = a; c++; return c;", "changing a variable"),
        ("let c; return a;", "gets its value later"),
        ("var c = a; return c;", "`var`"),
        ("for (;;) { return a; }", "loops"),
        ("while (a > 0) { return a; } return b;", "loops"),
        ("switch (a) { default: return b; }", "`switch`"),
        ("try { return a; } catch { return b; }", "`try`"),
        ("return a / b;", "can give a fraction"),
        ("return Math.floor(a / b + 1);", "can give a fraction"),
        ("return a * 0.09;", "fractions"),
        ("return Math.round(a);", "`Math.round`"),
        ("return Math.trunc(a);", "`Math.trunc`"),
        ("return Math.random();", "`Math.random`"),
        ("return Date.now();", "`Date.now`"),
        ("return a == b ? 1 : 2;", "`==`"),
        ("return a != b ? 1 : 2;", "`!=`"),
        ("return a | b;", "bits"),
        ("return a << 2;", "bits"),
        ("return ~a;", "bits"),
        ("return a ** 2;", "`**`"),
        ("return +a;", "`+`"),
        ("return a ? 1 : 2;", "true or false"),
        ("return a || b;", "true or false"),
        ("return !a ? 1 : 2;", "true or false"),
        ("return a ?? b;", "`??`"),
        ("return (a as number);", "type assertions"),
        ("return a!;", "type assertions"),
        ("const c: any = a; return c;", "only the types"),
        ("const c = { a }; return b;", "objects"),
        ("const { c } = a; return b;", "taking values apart"),
        ("const c = [a]; return b;", "arrays"),
        ("const c = \"x\"; return b;", "text"),
        ("const c = 1n; return b;", "`bigint`"),
        ("const c = null; return b;", "`null`"),
        ("const c = undefined; return b;", "`undefined` is not read"),
        ("const g = () => a; return b;", "function inside a function"),
        ("function g() {} return b;", "function inside a function"),
        ("return f(a - 1, b);", "calls itself"),
        ("return missing(a);", "`missing` is not read"),
        ("return total;", "outside the function"),
        ("return helper(a);", "takes 2 inputs and is given 1"),
        (
            "return helper(a, a > b);",
            "is `number`, but this is `boolean`",
        ),
        ("return a > b;", "is `number`, but this is `boolean`"),
        ("return a === (b > 1) ? 1 : 2;", "is compared with"),
        ("if (a > b) return 1;", "`f` can end without an answer"),
        (
            "const c = a; if (c > 3) throw new Error(); return c;",
            "move the check to the top",
        ),
        (
            "if (a > 3) return 1; throw new Error();",
            "move the check to the top",
        ),
        (
            "if (a > 3) { return 1; } else { throw new Error(); }",
            "mixed with answers",
        ),
        ("return generic(a);", "is generic"),
        ("return later(a);", "`async`"),
        ("return maybe(a);", "may be left out"),
        ("return Thing(a);", "classes"),
        ("return 9007199254740992;", "past 9007199254740991"),
    ];
    let rest = "let total = 0;\n\
        function helper(a: number, b: number): number { return a; }\n\
        function generic<T>(a: number): number { return a; }\n\
        async function later(a: number): number { return a; }\n\
        function maybe(a?: number): number { return 1; }\n\
        class Thing {}\n";
    std::thread::scope(|scope| {
        for chunk in bodies.chunks(bodies.len().div_ceil(8)) {
            scope.spawn(move || {
                for (body, why) in chunk {
                    let at = bodies.iter().position(|one| one.0 == *body).unwrap();
                    let (ok, out) = prove(
                        &format!("refused-{at}"),
                        &format!("export function f(a: number, b: number): number {{\n  {body}\n}}\n{rest}"),
                        "import { f } from \"./code.ts\";\nexport function p(a: number, b: number): boolean { return f(a, b) === 0; }\n",
                    );
                    assert!(!ok, "{body}: {out}");
                    assert!(out.contains(why), "{body}: {out}");
                    assert!(out.contains(": cannot read: "), "{body}: {out}");
                    assert!(out.contains("error: code.ts:"), "{body}: {out}");
                    let elsewhere = ["can end without", "generic", "async", "left out", "outside", "classes"];
                    if !elsewhere.iter().any(|one| why.contains(one)) {
                        assert!(out.contains("error: code.ts:2: "), "{body}: {out}");
                    }
                }
            });
        }
    });
}

#[test]
fn names_that_mean_something_else_are_refused() {
    let policy = "import { f } from \"./code.ts\";\nexport function p(a: number): boolean { return f(a) <= a; }\n";
    for (tag, code) in [
        (
            "math",
            "const Math = { floor: (x: number) => 7 };\nexport function f(a: number): number { return Math.floor(a); }\n",
        ),
        (
            "patched",
            "Math.floor = (x) => 7;\nexport function f(a: number): number { return Math.floor(a); }\n",
        ),
        (
            "local",
            "export function f(Math: number): number { return Math; }\n",
        ),
        (
            "assigned",
            "export function f(a: number): number { return a; }\nf = (a) => a + 1;\n",
        ),
        (
            "twice",
            "export function f(a: number): number { return a; }\nexport function f(a: number): number { return a + 1; }\n",
        ),
        (
            "not-typescript",
            "export function f(a: number): number { return a\n",
        ),
    ] {
        let (ok, out) = prove(&format!("names-{tag}"), code, policy);
        assert!(!ok && out.contains("cannot read"), "{tag}: {out}");
    }
}

#[test]
fn code_that_no_policy_calls_may_be_anything() {
    let (ok, out) = prove(
        "rest",
        "import fs from \"node:fs\";\nlet total = 0;\nclass Store { items: string[] = []; }\n\
         export async function save(x: any) { for (const y of x) total += y; }\n\
         export function f(a: number): number { return a; }\n",
        "import { f } from \"./code\";\nexport function p(a: number): boolean { return f(a) === a; }\n",
    );
    assert!(ok, "{out}");
}

#[test]
fn numbers_past_what_a_number_counts_exactly_do_not_pass() {
    // In JavaScript 2^53 + 1 is 2^53, so this is false for the largest input.
    let (ok, out) = claim("plus", "return a + 1;", "f(a, b) > a");
    assert!(!ok, "{out}");
    assert!(
        out.contains("error: code.ts:2: policy p is not proven: this goes past 9007199254740991"),
        "{out}"
    );
    assert!(out.contains("a = 9007199254740991"), "{out}");

    // 2^32 * 2^32 is 0 in the 64 bits the proof counts with.
    let limits = "if (a < 0 || a > 4294967296 || b < 0 || b > 4294967296) throw new Error();";
    let (ok, out) = claim(
        "times",
        &format!("{limits} return Math.min(a * b, 0);"),
        "f(a, b) === 0",
    );
    assert!(
        !ok && out.contains("code.ts:2: policy p is not proven"),
        "{out}"
    );

    // The check comes too late: the number it looks at is already wrong.
    let (ok, out) = prove(
        "late",
        "function small(x: number): void { if (x > 100) throw new Error(); }\n\
         export function f(a: number): number {\n  small(a * a);\n  return a;\n}\n",
        "import { f } from \"./code.ts\";\nexport function p(a: number): boolean { return f(a) <= 10; }\n",
    );
    assert!(
        !ok && out.contains("code.ts:3: policy p is not proven"),
        "{out}"
    );

    let (ok, out) = claim(
        "fits",
        "if (a < 0 || a > 94906265) throw new Error(); return a * a;",
        "f(a, b) >= a",
    );
    assert!(ok, "{out}");
}

#[test]
fn divisions_that_are_not_whole_division_do_not_pass() {
    let (ok, out) = claim(
        "negative",
        "return Math.floor(a / 2);",
        "f(a, b) <= a || a < 0",
    );
    assert!(!ok && out.contains("goes below 0"), "{out}");
    let (ok, out) = claim(
        "zero",
        "if (a < 0) throw new Error(); return Math.floor(a / b);",
        "f(a, b) <= a",
    );
    assert!(!ok && out.contains("not always 1 or more"), "{out}");
    let (ok, out) = claim("rest", "return a % b;", "f(a, b) <= a || a < 0");
    assert!(!ok && out.contains("divides by 0"), "{out}");
    // Where the condition rules it out, it is no problem.
    let (ok, out) = claim(
        "guarded",
        "return a >= 0 && b > 0 ? Math.floor(a / b) : 0;",
        "f(a, b) <= Math.max(a, 0)",
    );
    assert!(ok, "{out}");
}

#[test]
fn a_policy_about_nothing_does_not_pass() {
    for (tag, body, policy) in [
        (
            "never",
            "if (a > 0 || a <= 0) throw new Error(); return a;",
            "f(a, b) === 7",
        ),
        (
            "apart",
            "if (a < 5) throw new Error(); return a;",
            "f(a, b) > 0 && f(3, b) > 0",
        ),
    ] {
        let (ok, out) = claim(tag, body, policy);
        assert!(
            !ok && out.contains("policy p covers no input"),
            "{tag}: {out}"
        );
    }
}

#[test]
fn inputs_the_code_leaves_open_are_named() {
    let (ok, out) = claim(
        "open",
        "if (!Number.isInteger(a) || a < 0 || a > 9) throw new Error(); return Math.min(a, b);",
        "f(a, b) <= a",
    );
    assert!(ok, "{out}");
    assert_eq!(
        out,
        "holds: p\n\
         \x20 note: proven for whole numbers only; the code does not refuse fractions in b (`Number.isInteger`)\n\
         \x20 note: proven for numbers up to 9007199254740991 only; the code does not refuse larger ones in b\n"
    );
    // What is not about an input on its own says nothing about it.
    let (ok, out) = claim(
        "sum",
        "if (!Number.isInteger(a + b)) throw new Error(); return 0;",
        "f(a, b) === 0",
    );
    assert!(!ok || out.contains("fractions in a, b"), "{out}");
    // A policy may leave inputs out before it calls the code.
    let (ok, out) = prove(
        "ordered",
        "export function f(a: number): number {\n\
         \x20 if (!Number.isInteger(a) || a < 0 || a > 900) throw new Error();\n  return Math.floor(a / 7);\n}\n",
        "import { f } from \"./code.ts\";\n\
         export function p(low: number, high: number): boolean {\n  if (low > high) return true;\n  return f(low) <= f(high);\n}\n",
    );
    assert_eq!((ok, out.as_str()), (true, "holds: p\n"));
}

#[test]
fn a_policy_file_without_a_policy_does_not_pass() {
    let code = "export function f(a: number): number { return a; }\n";
    for (tag, policies, why) in [
        (
            "none",
            "function p(a: number): boolean { return a > a; }\n",
            "it has no policy",
        ),
        (
            "number",
            "export function p(a: number): number { return a; }\n",
            "does not answer `boolean`",
        ),
        (
            "package",
            "import { f } from \"pay\";\nexport function p(a: number): boolean { return f(a) > 0; }\n",
            "comes from the package `pay`",
        ),
        (
            "gone",
            "import { f } from \"./gone.ts\";\nexport function p(a: number): boolean { return f(a) > 0; }\n",
            "which does not exist",
        ),
        (
            "name",
            "import { g } from \"./code.ts\";\nexport function p(a: number): boolean { return g(a) > 0; }\n",
            "does not export `g`",
        ),
    ] {
        let (ok, out) = prove(&format!("file-{tag}"), code, policies);
        assert!(!ok && out.contains(why), "{tag}: {out}");
    }
    let dir = temp_project("prove-usage", &[]);
    for args in [
        &["prove"][..],
        &["prove", "gone.policy.ts"],
        &["prove", "a", "b"],
    ] {
        assert!(!axiom(&dir, args).0, "{args:?}");
    }
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?}: {out:?}");
}

fn repository(tag: &str, code: &str, policies: &str) -> PathBuf {
    let dir = temp_project(
        &format!("prove-base-{tag}"),
        &[("src/code.ts", code), ("src/p.policy.ts", policies)],
    );
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "before"]);
    dir
}

#[test]
fn base_shows_which_answers_changed() {
    let code = "const RATE = 9;\n\
        export function fee(a: number): number {\n  if (!Number.isInteger(a) || a < 0 || a > 1000) throw new Error();\n  return Math.floor((a * RATE) / 100);\n}\n\
        export function same(a: number): number { return Math.max(a, 0); }\n\
        export function twice(a: number): number { return fee(a) * 2; }\n\
        export function gone(a: number): number { return a; }\n\
        export function wider(a: number): number { return a; }\n\
        export function limit(a: number): number { if (a < 0 || a > 10) throw new Error(); return a; }\n\
        export function text(a: string): string { return a; }\n";
    let policies = "import { fee } from \"./code.ts\";\nexport function p(a: number): boolean { return fee(a) <= a; }\n";
    let dir = repository("changed", code, policies);
    let run = |args: &[&str]| {
        let mut all = vec!["prove", "src/p.policy.ts", "--base", "main"];
        all.extend(args);
        axiom(&dir, &all)
    };
    assert_eq!(run(&[]), (true, "holds: p\n".to_string()));

    let after = code
        .replace("RATE = 9", "RATE = 8")
        .replace("Math.max(a, 0)", "(a > 0 ? a : 0)")
        .replace("export function gone", "function gone")
        .replace("wider(a: number)", "wider(a: number, b: number)")
        .replace("a > 10)", "a > 9)");
    fs::write(dir.join("src/code.ts"), after).unwrap();
    let (ok, out) = run(&[]);
    // Changes are shown, not failed.
    assert!(ok, "{out}");
    assert_eq!(
        out,
        "holds: p\n\
         since main: src/code.ts: fee(45) was 4 and is now 3\n\
         since main: src/code.ts: twice(45) was 8 and is now 6\n\
         since main: src/code.ts: gone is no longer exported\n\
         since main: src/code.ts: wider took (a: number) and now takes (a: number, b: number)\n\
         since main: src/code.ts: limit(10) was 10 and is now an error\n\
         since main: src/code.ts: text is not compared: cannot read src/code.ts:11: only the types `number` and `boolean` are read; split other values into numbers\n"
    );
    let (_, out) = run(&["--json"]);
    let report: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        report["changes"][0],
        serde_json::json!({
            "file": "src/code.ts", "change": "answer", "function": "fee", "inputs": { "a": 45 },
            "before": { "answer": 4 }, "after": { "answer": 3 },
        })
    );

    fs::write(
        dir.join("src/p.policy.ts"),
        policies.replace("<= a", "<= a + 1"),
    )
    .unwrap();
    let (ok, out) = run(&[]);
    assert!(ok, "{out}");
    assert!(
        out.contains("since main: src/p.policy.ts: the policies changed\n"),
        "{out}"
    );
    let (ok, out) = axiom(&dir, &["prove", "src/p.policy.ts", "--base", "nowhere"]);
    assert!(!ok && out.contains("git knows no branch"), "{out}");
}

/// Code that grows out of hand ends with a message, and soon.
#[test]
fn code_that_is_too_large_is_refused() {
    use std::fmt::Write as _;
    let policy = "import { f } from \"./code.ts\";\nexport function p(a: number): boolean { return f(a) >= a; }\n";
    let mut doubling = "function g0(a: number): number { return Math.max(a, 1); }\n".to_string();
    let mut branching = "export function f(a: number): number {\n".to_string();
    let mut long = format!("{branching}  const c0 = a;\n");
    for n in 1..40 {
        let before = n - 1;
        let _ = writeln!(
            doubling,
            "function g{n}(a: number): number {{ return Math.max(g{before}(a), g{before}(a)); }}"
        );
        let _ = writeln!(branching, "  if (a > {n}) {{ if (a < -{n}) return a; }}");
    }
    for n in 1..5000 {
        let _ = writeln!(long, "  const c{n} = Math.max(c{}, {n});", n - 1);
    }
    doubling += "export function f(a: number): number { return g39(a); }\n";
    branching += "  return a;\n}\n";
    long += "  return c4999;\n}\n";
    let deep = format!(
        "export function f(a: number): number {{ return {}a{}; }}\n",
        "-(".repeat(3000),
        ")".repeat(3000)
    );
    for (tag, code, why) in [
        ("doubling", doubling, "too many cases"),
        ("branching", branching, "too many cases"),
        ("long", long, "it is too large"),
        ("deep", deep, "nested too deeply"),
    ] {
        let (ok, out) = prove(&format!("large-{tag}"), &code, policy);
        assert!(!ok && out.contains(why), "{tag}: {out}");
    }
}
