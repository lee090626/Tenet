//! A promises file: what must hold between the answers of rules in other files.
//!
//! ```text
//! from rules: refund, order_total
//!
//! promise refund_within_paid(price, qty, days)
//!   need days <= 30
//!   refund(price, qty, days) <= order_total(price, qty)
//! ```
//!
//! Each promise is read as a rule that answers 1 when its condition holds and
//! 0 when it does not, line for line, so types, lists and `from` lines work as
//! they do in a rule file.

use crate::simple::{named_value, strip_comment};

/// The answer [`as_rules`] writes after a promise's condition: 1 where the
/// condition holds, 0 elsewhere.
pub(crate) const HOLDS: &str = "__holds";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Promise {
    pub name: String,
    pub line: usize,
}

/// The promises of a file, and the file as rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromiseFile {
    pub promises: Vec<Promise>,
    pub rules: String,
}

/// The promise header on an unindented line: what follows `promise `.
fn header(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("promise ")?.trim_start();
    rest.contains('(').then_some(rest)
}

/// Whether `source` holds promises, so it is not a rule file.
pub fn has_promises(source: &str) -> bool {
    source.lines().any(|line| header(line).is_some())
}

/// Reads a promises file. An error names the line: `line N: ...`.
pub fn promise_file(source: &str) -> Result<PromiseFile, String> {
    let mut promises: Vec<Promise> = Vec::new();
    let mut rules: Vec<String> = Vec::new();
    // Whether the open promise has its condition; `None` outside a promise.
    let mut stated: Option<bool> = None;
    let unstated = |promises: &[Promise]| match promises.last() {
        Some(last) => format!(
            "line {}: promise `{}` needs a condition on its last line",
            last.line, last.name
        ),
        None => "expected `promise name(a, b)`".to_string(),
    };
    for (index, raw) in source.lines().enumerate() {
        let line = index + 1;
        let text = strip_comment(raw).trim_end();
        let trimmed = text.trim_start();
        if trimmed.is_empty() {
            rules.push(String::new());
            continue;
        }
        if trimmed.len() == text.len() {
            if stated == Some(false) {
                return Err(unstated(&promises));
            }
            if text.starts_with("from ") {
                stated = None;
                rules.push(text.to_string());
                continue;
            }
            let Some(rest) = header(text) else {
                return Err(format!(
                    "line {line}: a promises file holds only `from` lines and `promise name(a, b)` blocks; put rules in another file"
                ));
            };
            if rest.ends_with("decimals") || rest.ends_with("decimal") {
                return Err(format!(
                    "line {line}: promises about rules with decimals are not supported yet"
                ));
            }
            let name = rest.split('(').next().unwrap_or_default().trim();
            if promises.iter().any(|known| known.name == name) {
                return Err(format!("line {line}: promise `{name}` is already written"));
            }
            promises.push(Promise {
                name: name.to_string(),
                line,
            });
            stated = Some(false);
            rules.push(rest.to_string());
            continue;
        }
        match stated {
            None => {
                return Err(format!(
                    "line {line}: expected `promise name(a, b)` above this line"
                ));
            }
            Some(true) => {
                return Err(format!(
                    "line {line}: a promise ends with one condition; join two with `and`, or write another promise"
                ));
            }
            Some(false) => {}
        }
        if trimmed.contains("->") {
            return Err(format!(
                "line {line}: a promise has a condition that must hold, not an answer; write it without `->`"
            ));
        }
        if let Some(word) = ["promise", "example", "hint"].into_iter().find(|word| {
            trimmed
                .strip_prefix(word)
                .is_some_and(|rest| rest.starts_with(' '))
        }) {
            return Err(format!(
                "line {line}: `{word}` does not belong inside a promise; write the condition alone"
            ));
        }
        if trimmed.starts_with("need ") || named_value(trimmed).is_some() {
            rules.push(text.to_string());
        } else {
            stated = Some(true);
            rules.push(format!("{text} -> {HOLDS}"));
        }
    }
    if stated == Some(false) || promises.is_empty() {
        return Err(unstated(&promises));
    }
    Ok(PromiseFile {
        promises,
        rules: rules.join("\n"),
    })
}

/// An error from reading [`PromiseFile::rules`], showing the line as the user
/// wrote it.
pub fn promise_error(error: String, source: &str) -> String {
    match error.rsplit_once("\n  ") {
        Some((message, shown)) if shown.contains(" | ") => {
            // The condition is read as the `if` of a rule.
            let message = message.replace(
                "if condition must be boolean",
                "a promise ends with a condition, like `fee(a) <= a`",
            );
            crate::simple::show_source_line(message, source)
        }
        _ => error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "from rules: fee, total\n\n# note\npromise fee_fits(a, b)\n  need a <= b # both\n  most = max(b, 5)\n  fee(a) <= most\n\npromise same(a)\n  fee(a) is total(a)\n";

    #[test]
    fn a_promise_becomes_a_rule_on_the_same_lines() {
        let file = promise_file(FILE).unwrap();
        let names: Vec<_> = file.promises.iter().map(|p| (&*p.name, p.line)).collect();
        assert_eq!(names, [("fee_fits", 4), ("same", 9)]);
        assert_eq!(file.rules.lines().count(), FILE.lines().count());
        let module = crate::parse_module(&file.rules).unwrap();
        assert_eq!(module.contracts.len(), 2);
        let answer = module.contracts[1].result_value().unwrap();
        assert!(format!("{answer:?}").starts_with("If("), "{answer:?}");
    }

    #[test]
    fn a_file_that_is_not_only_promises_is_refused_by_line() {
        for (source, expected) in [
            ("", "expected `promise name(a, b)`"),
            ("from rules: fee\n", "expected `promise name(a, b)`"),
            ("fee(a)\n  always -> a\n", "line 1: a promises file holds"),
            ("promise p(a)\n", "line 1: promise `p` needs a condition"),
            (
                "promise p(a)\n  need a <= 1\npromise q(a)\n  a <= 1\n",
                "line 1: promise `p` needs a condition",
            ),
            (
                "promise p(a)\n  a <= 1\n  a <= 2\n",
                "line 3: a promise ends",
            ),
            ("promise p(a)\n  always -> 1\n", "line 2: a promise has"),
            ("promise p(a)\n  promise a <= 1\n", "line 2: `promise`"),
            (
                "promise p(a)\n  a <= 1\npromise p(b)\n  b <= 1\n",
                "line 3: promise `p` is already",
            ),
            (
                "promise p(a) with 2 decimals\n  a <= 1\n",
                "line 1: promises about rules with decimals",
            ),
            ("from r: f\n  a <= 1\n", "line 2: expected `promise"),
        ] {
            let error = promise_file(source).unwrap_err();
            assert!(error.starts_with(expected), "{source:?}: {error}");
        }
    }

    #[test]
    fn only_a_promise_header_makes_a_promises_file() {
        assert!(has_promises(FILE));
        assert!(!has_promises(
            "fee(a)\n  always -> a\n  promise answer >= (a)\n"
        ));
    }
}
