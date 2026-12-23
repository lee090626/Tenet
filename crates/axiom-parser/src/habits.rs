//! Advice for lines written the way another language writes them.
//!
//! The usual author of a rule is an AI agent, and its first try often mixes in
//! JavaScript or Python. Each mistake here is answered with what to write
//! instead, so the error alone is enough to fix the line.

/// The text outside quotes, so a text answer is never mistaken for code.
fn code(text: &str) -> String {
    let mut out = String::new();
    let mut quoted = false;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => quoted = !quoted,
            // `\"` does not end the text.
            '\\' if quoted => {
                chars.next();
            }
            _ if !quoted => out.push(c),
            _ => {}
        }
    }
    out
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|word| !word.is_empty())
}

fn first_word(text: &str) -> &str {
    words(text).next().unwrap_or_default()
}

/// Advice for a whole line that is no kind of rule line.
pub(crate) fn line(line: &str, rule: &str) -> Option<String> {
    for ending in ["with big numbers", "can be negative", "decimals", "decimal"] {
        if line.ends_with(ending) && (line.starts_with("with ") || line == ending) {
            return Some(format!(
                "`{line}` belongs at the end of the name line: `{rule}(...) {line}`"
            ));
        }
    }
    let advice = match first_word(line) {
        "return" => "write the answer as `else -> value`; there is no `return`",
        "if" | "elif" => "write `condition -> value` on one line; there is no `if`",
        "else" => "write `else -> value` on one line",
        "require" | "requires" | "assert" => "write `need condition`",
        "ensure" | "ensures" => "write `promise condition` after the `->` lines",
        "for" | "while" => {
            "there are no loops; write the answer as arithmetic, or use `repeat count` (docs/writing-specs.md)"
        }
        _ if line.starts_with(['{', '}']) => "there are no `{` or `}`; indent the lines of a rule",
        _ if line.starts_with("//") || line.starts_with("/*") => "a note starts with `#`",
        "need" | "promise" => {
            "write `need condition` or `promise condition`, with a space after the word"
        }
        _ if line.contains("=>") => "write `condition -> value` with `->`; at least is `>=`",
        // A calculation alone, as the last line of a function would be.
        _ if line.contains(['+', '-', '*', '/', '(']) && !line.contains('=') => {
            return Some(format!(
                "this line says neither when nor what for; if it is the answer, write `else -> {line}`"
            ));
        }
        _ => return None,
    };
    Some(advice.to_string())
}

/// Advice for a line that names a value or has an answer (`->`).
pub(crate) fn answer(line: &str) -> Option<String> {
    let first = first_word(line);
    let rest = line.strip_prefix(first)?.trim_start();
    let names_a_value = rest.split_once('=').is_some_and(|(name, value)| {
        !value.starts_with('=') && words(name).next() == Some(name.trim())
    });
    if matches!(first, "let" | "const" | "var") && names_a_value {
        return Some(format!("write `{rest}` without `{first}`"));
    }
    if !line.contains("->") {
        return None;
    }
    match first {
        "if" | "elif" if !rest.starts_with(['-', '<', '>', '+', '*', '/']) => {
            Some(format!("write `{rest}` without `{first}`"))
        }
        "else" => rest.strip_prefix("if ").map(|rest| {
            format!(
                "write `{}` without `else if`; the first line that matches gives the answer",
                rest.trim_start()
            )
        }),
        _ => None,
    }
}

/// Advice for every operator in an expression that Tenet writes another way.
pub(crate) fn expression(text: &str) -> Option<String> {
    let mut text = code(text);
    let mut advice = Vec::new();
    for (found, instead) in [
        ("===", "`is`"),
        ("!==", "`is not`"),
        ("==", "`is`"),
        ("!=", "`is not`"),
        ("&&", "`and`"),
        ("||", "`or`"),
    ] {
        if text.contains(found) {
            advice.push(format!("write {instead} instead of `{found}`"));
            // `==` is not also found inside `===`.
            text = text.replace(found, " ");
        }
    }
    let conditional = text.contains('?') || words(&text).any(|word| word == "if");
    for (found, instead) in [
        (
            text.contains("//"),
            "a note starts with `#`; for division write `/`, which rounds down",
        ),
        (
            text.contains('%'),
            "write `a mod b` for what is left after dividing; `%` is not used (3 percent is `price * 3 / 100`)",
        ),
        (
            conditional,
            "an answer cannot choose between values; write one `condition -> value` line for each case, then `else -> value`",
        ),
        (
            text.contains("Math."),
            "there is no `Math`; use `min(a, b)`, `max(a, b)`, `round(a / b)`, `up(a / b)`, or `/`, which rounds down",
        ),
    ] {
        if found {
            advice.push(instead.to_string());
        }
    }
    (!advice.is_empty()).then(|| advice.join("; and "))
}

/// `; did you mean ...?`, or what there is to choose from.
pub(crate) fn did_you_mean<'a>(name: &str, known: impl Iterator<Item = &'a str>) -> String {
    // Names the translation adds are not the author's.
    let known: Vec<&str> = known.filter(|known| !known.contains("__")).collect();
    let near = known
        .iter()
        .map(|known| (distance(name, known), known))
        .filter(|(steps, known)| {
            let length = known.chars().count();
            *steps < length && *steps <= length.div_ceil(3)
        })
        .min();
    if let Some((_, near)) = near {
        return format!("; did you mean `{near}`?");
    }
    // More would bury the message.
    if known.is_empty() || known.len() > 12 {
        return String::new();
    }
    let known: Vec<String> = known.iter().map(|known| format!("`{known}`")).collect();
    format!("; the names here are {}", known.join(", "))
}

/// Advice for a call to a rule that does not exist.
pub fn unknown_call_hint<'a>(name: &str, known: impl Iterator<Item = &'a str>) -> String {
    let built_in = match name {
        "floor" | "int" | "trunc" => "`/` already rounds down",
        "ceil" | "ceiling" | "roundup" => "write `up(a / b)`",
        "abs" => "write one `->` line for each sign",
        "if" => "write one `condition -> value` line for each case",
        _ => return did_you_mean(name, known),
    };
    format!("; {built_in}")
}

/// The letters to add, drop, change or swap to get from `a` to `b`.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    // Names have no length limit, and this takes the product of the two.
    if a.len().max(b.len()) > 64 {
        return usize::MAX;
    }
    let mut rows = vec![(0..=b.len()).collect::<Vec<usize>>()];
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let mut best = (rows[i - 1][j] + 1)
                .min(row[j - 1] + 1)
                .min(rows[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]));
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(rows[i - 2][j - 2] + 1);
            }
            row.push(best);
        }
        rows.push(row);
    }
    rows[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use crate::{parse, parse_module};

    fn error(body: &str) -> String {
        parse(&format!("fee(price, count)\n  need price <= 1000\n{body}"))
            .expect_err("the rule has a mistake")
    }

    /// Each mistake, and the words its error must have to fix it.
    #[test]
    fn a_habit_from_another_language_is_answered_with_what_to_write() {
        for (body, advice) in [
            (
                "  price == 3 -> 1\n  else -> 2\n",
                "write `is` instead of `==`",
            ),
            (
                "  price != 3 -> 1\n  else -> 2\n",
                "write `is not` instead of `!=`",
            ),
            (
                "  price > 3 && count > 1 -> 1\n  else -> 2\n",
                "write `and` instead of `&&`",
            ),
            (
                "  price > 3 || count > 1 -> 1\n  else -> 2\n",
                "write `or` instead of `||`",
            ),
            ("  else -> price % 7\n", "write `a mod b`"),
            ("  else -> price // 7\n", "for division write `/`"),
            (
                "  else -> price > 3 ? 1 : 2\n",
                "one `condition -> value` line for each case",
            ),
            (
                "  else -> 1 if price > 3 else 2\n",
                "one `condition -> value` line for each case",
            ),
            ("  else -> Math.floor(price / 3)\n", "there is no `Math`"),
            (
                "  if price > 3 -> 1\n  else -> 2\n",
                "write `price > 3 -> 1` without `if`",
            ),
            (
                "  price > 9 -> 1\n  else if price > 3 -> 2\n  else -> 3\n",
                "write `price > 3 -> 2` without `else if`",
            ),
            (
                "  let half = price / 2\n  else -> half\n",
                "write `half = price / 2` without `let`",
            ),
            ("  price - count\n", "write `else -> price - count`"),
            ("  price > 3 => 1\n", "with `->`"),
            ("  need(price <= 9)\n", "with a space"),
            ("  return price\n", "write the answer as `else -> value`"),
            ("  if (price > 3) {\n", "there is no `if`"),
            (
                "  with big numbers\n  else -> price\n",
                "`fee(...) with big numbers`",
            ),
            (
                "  price == 3 -> count > 1 ? 1 : 2\n  else -> 2\n",
                "write `is` instead of `==`; and an answer cannot choose",
            ),
            ("  else -> pric\n", "did you mean `price`?"),
            ("  else -> total\n", "the names here are `price`, `count`"),
        ] {
            let error = error(body);
            assert!(error.contains(advice), "{body}{error}");
        }
    }

    #[test]
    fn a_text_answer_may_hold_any_symbol() {
        let source = "grade(score)\n  score > 90 -> \"A && B == 100% // if?\"\n  else -> \"B\"\n";
        assert!(parse_module(source).is_ok());
        let source = r#"grade(score)
  score > 90 -> "say \"50%\" if?"
  else -> "B"
"#;
        assert!(parse_module(source).is_ok());
    }

    #[test]
    fn names_that_look_like_other_languages_still_work() {
        let source = "fee(var, x)\n  need x <= 9\n  var is 1 and x <= 5 -> 2\n  else -> x\n";
        assert!(parse_module(source).is_ok(), "{:?}", parse_module(source));
        let source = "fee(iffy, returned)\n  need iffy <= 10\n  let_in = iffy + 1\n  iffy > 3 -> let_in\n  else -> returned\n";
        assert!(parse_module(source).is_ok(), "{:?}", parse_module(source));
    }

    /// One run shows every mistake, each with its own line.
    #[test]
    fn every_mistake_in_a_file_is_reported_at_once() {
        let source = "a(x)\n  x == 1 -> 1\n  x == 2 -> 2\n  else -> 3\n\nb(x)\n  x > 1 -> 1\n\nc(x)\n  else -> x % 2\n";
        let error = parse_module(source).expect_err("three rules have mistakes");
        let lines: Vec<&str> = error.lines().collect();
        assert_eq!(lines.len(), 8, "{error}");
        for (index, start) in ["line 2: ", "line 3: ", "line 7: ", "line 10: "]
            .iter()
            .enumerate()
        {
            assert!(lines[index * 2].starts_with(start), "{error}");
        }
        assert_eq!(lines[1], "  2 |   x == 1 -> 1");
    }

    #[test]
    fn every_rule_out_of_range_is_reported_at_once() {
        let source = "a(x)\n  else -> x + 1\n\nb(x)\n  else -> x * 2\n\nc(x)\n  need x <= 5\n  else -> a(x) + 1\n";
        let error = parse_module(source).expect_err("two rules may overflow");
        assert!(error.lines().any(|line| line.starts_with("a: ")), "{error}");
        assert!(error.lines().any(|line| line.starts_with("b: ")), "{error}");
        assert!(
            !error.lines().any(|line| line.starts_with("c: ")),
            "{error}"
        );
    }

    #[test]
    fn a_rule_with_one_answer_takes_else_or_always() {
        let read = |word: &str| parse_module(&format!("a(x)\n  {word} -> x / 2\n"));
        assert_eq!(read("else"), read("always"));
        assert!(read("else").is_ok());
    }
}
