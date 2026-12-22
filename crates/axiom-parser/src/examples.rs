//! `example` lines: a one-line test written inside a rule.
//!
//! ```text
//! fee(total)
//!   total >= 50000 -> 0
//!   else -> 3000
//!   example fee(50000) is 0
//! ```
//!
//! They say nothing about what the rule is, so they are blanked (line for
//! line) before any expansion reads the source. The CLI checks them against
//! the proven rules.

use std::borrow::Cow;

use crate::simple::{is_simple, show_source_line, strip_comment};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Example {
    pub line: usize,
    /// The rule the line is written under.
    pub rule: String,
    /// `goods` in `quote(5000, 2).goods`; dotted when nested.
    pub field: Option<String>,
    /// The inputs as written.
    pub inputs: Vec<String>,
    /// The answer as written.
    pub answer: String,
    /// The call as written: `quote(5000, 2).goods`.
    pub call: String,
    /// The whole line without indentation and comment.
    pub text: String,
}

/// The `example` lines of a file, in order.
pub fn examples(source: &str) -> Result<Vec<Example>, String> {
    Ok(read(source)?.into_iter().map(|(_, e)| e).collect())
}

/// `source` with its `example` lines made empty, so line numbers stay.
pub(crate) fn blank(source: &str) -> Result<Cow<'_, str>, String> {
    let found = read(source)?;
    if found.is_empty() {
        return Ok(Cow::Borrowed(source));
    }
    let mut lines: Vec<&str> = source.lines().collect();
    for (index, _) in found {
        lines[index] = "";
    }
    Ok(Cow::Owned(lines.join("\n")))
}

fn is_name(text: &str) -> bool {
    text.chars()
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_')
        && text.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// What follows `example ` when the line is an example line: `name(...`.
/// Any other line (`example = x + 1`) keeps its own meaning.
fn example_rest(trimmed: &str) -> Option<&str> {
    let rest = trimmed.strip_prefix("example ")?.trim_start();
    let (name, _) = rest.split_once('(')?;
    is_name(name.trim_end()).then_some(rest)
}

/// Each example line with its index among the lines.
fn read(source: &str) -> Result<Vec<(usize, Example)>, String> {
    let mut found = Vec::new();
    if !is_simple(source) {
        return Ok(found);
    }
    // The rule whose block the lines are in, if they are in one.
    let mut rule: Option<&str> = None;
    for (index, raw) in source.lines().enumerate() {
        let text = strip_comment(raw);
        let trimmed = text.trim();
        if trimmed.is_empty() {
            continue;
        }
        let indented = text.starts_with(' ') || text.starts_with('\t');
        if !indented {
            rule = ["page ", "from ", "use ", "type ", "effect "]
                .iter()
                .all(|word| !trimmed.starts_with(word))
                .then(|| trimmed.split_once('('))
                .flatten()
                .map(|(name, _)| name.trim());
        }
        let Some(rest) = example_rest(trimmed) else {
            continue;
        };
        let line = index + 1;
        let example = match rule {
            Some(rule) if indented => parse(rest, trimmed, line, rule),
            _ => Err("put an `example` line inside the rule it tests, indented".to_string()),
        };
        let example = example
            .map_err(|message| show_source_line(format!("line {line}: {message}"), source))?;
        found.push((index, example));
    }
    Ok(found)
}

fn parse(rest: &str, text: &str, line: usize, rule: &str) -> Result<Example, String> {
    let form = || format!("write an example as `example {rule}(inputs) is answer`");
    let (name, after) = rest.split_once('(').ok_or_else(form)?;
    if name.trim() != rule {
        return Err(format!(
            "this `example` is under `{rule}`, so write `example {rule}(...) is ...`"
        ));
    }
    let close = closing(after).ok_or_else(form)?;
    let inputs = split_items(&after[..close]);
    if let Some(bad) = inputs.iter().find(|input| !is_literal_text(input)) {
        return Err(format!(
            "`{bad}` is not a value: an example takes numbers, names, quoted texts and lists"
        ));
    }
    let (path, answer) = after[close + 1..].split_once(" is ").ok_or_else(form)?;
    let path = path.trim();
    let field = match path.strip_prefix('.') {
        None if path.is_empty() => None,
        Some(field) if field.split('.').all(is_name) => Some(field.to_string()),
        _ => return Err(form()),
    };
    let answer = answer.trim();
    if !is_literal_text(answer) {
        return Err(format!(
            "`{answer}` is not a value: the answer of an example is a number, a name, a quoted text or a list"
        ));
    }
    let call_end = rest.len() - after.len() + close + 1;
    let call = match &field {
        Some(field) => format!("{}.{field}", &rest[..call_end]),
        None => rest[..call_end].to_string(),
    };
    Ok(Example {
        line,
        rule: rule.to_string(),
        field,
        inputs: inputs.into_iter().map(String::from).collect(),
        answer: answer.to_string(),
        call,
        text: text.to_string(),
    })
}

/// Where the `)` that closes the call is.
fn closing(text: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut quoted = false;
    for (at, c) in text.char_indices() {
        match c {
            '"' => quoted = !quoted,
            _ if quoted => {}
            '(' | '[' => depth += 1,
            ')' if depth == 0 => return Some(at),
            ')' | ']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    None
}

/// The values between commas, not those inside brackets or quotes.
pub fn split_items(text: &str) -> Vec<&str> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    let mut items = Vec::new();
    let mut depth = 0usize;
    let mut quoted = false;
    let mut start = 0;
    for (at, c) in text.char_indices() {
        match c {
            '"' => quoted = !quoted,
            _ if quoted => {}
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                items.push(text[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
    }
    items.push(text[start..].trim());
    items
}

/// A number, a name, a quoted text, or a list of those.
fn is_literal_text(text: &str) -> bool {
    match text.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
        Some(inner) => split_items(inner).iter().all(|item| is_scalar_text(item)),
        None => is_scalar_text(text),
    }
}

fn is_scalar_text(text: &str) -> bool {
    if let Some(inner) = text.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
        return !inner.contains('"');
    }
    let digits = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_ascii_digit());
    let number = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = number.split_once('.').unwrap_or((number, "0"));
    (digits(whole) && digits(fraction)) || is_name(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_module;

    const FEE: &str = "fee(total)\n  total >= 50000 -> 0\n  else -> 3000\n";

    #[test]
    fn reads_the_call_and_the_answer() {
        let source = "quote(a, b[n]) -> Bill\n  example quote(-5, [1, 2], \"a,)\").goods.tax is 12.50 # note\n";
        let [example] = &examples(source).unwrap()[..] else {
            panic!("one example");
        };
        assert_eq!(example.line, 2);
        assert_eq!(example.rule, "quote");
        assert_eq!(example.field.as_deref(), Some("goods.tax"));
        assert_eq!(example.inputs, ["-5", "[1, 2]", "\"a,)\""]);
        assert_eq!(example.answer, "12.50");
        assert_eq!(example.call, "quote(-5, [1, 2], \"a,)\").goods.tax");
    }

    #[test]
    fn examples_change_no_contract() {
        let with = format!("{FEE}  example fee(50000) is 0\n  example fee(1) is 3000\n");
        assert_eq!(
            parse_module(&with).unwrap().contracts,
            parse_module(FEE).unwrap().contracts
        );
        // A self-calling rule would take the line for a call.
        let down =
            "down(n)\n  need n <= 5\n  n is 0 -> 0\n  else -> value + 1\n  promise answer is n\n";
        let down = down.replace("value", "down(n - 1)");
        assert_eq!(
            parse_module(&format!("{down}  example down(3) is 3\n"))
                .unwrap()
                .contracts,
            parse_module(&down).unwrap().contracts
        );
    }

    #[test]
    fn a_value_named_example_stays_a_value() {
        let source = "f(x)\n  need x <= 5\n  example = x + 1\n  always -> example\n";
        assert!(examples(source).unwrap().is_empty());
        parse_module(source).unwrap();
    }

    #[test]
    fn a_wrong_form_shows_the_written_line() {
        for line in [
            "example fee(1) is 1 + 2",
            "example fee(total=1) is 0",
            "example fee(1) = 0",
            "example fee(1) is",
            "example other(1) is 0",
        ] {
            let error = parse_module(&format!("{FEE}  {line}\n")).unwrap_err();
            assert!(error.starts_with("line 4: "), "{error}");
            assert!(error.ends_with(&format!("\n  4 |   {line}")), "{error}");
        }
    }

    #[test]
    fn an_example_outside_a_rule_is_an_error() {
        for source in [
            format!("{FEE}example fee(1) is 0\n"),
            format!("{FEE}\npage Main\n  example fee(1) is 0\n"),
        ] {
            let error = parse_module(&source).unwrap_err();
            assert!(error.contains("inside the rule it tests"), "{error}");
        }
    }
}
