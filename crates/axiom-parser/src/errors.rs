//! Every mistake of a file in one run. Reading stops at the first mistake of
//! some kinds; the block that holds it is left out, with the blocks that need
//! it, and the rest is read again.

use std::collections::{BTreeSet, HashMap};

use crate::{AnswerRange, Module, parse_module_known, simple};

/// Files are read again at most this often, which bounds the work.
const MAX_ROUNDS: usize = 20;

/// [`parse_module_known`], with every mistake it can find in the error.
pub(crate) fn parse_all(
    input: &str,
    known: &[AnswerRange],
) -> Result<(Module, Vec<AnswerRange>), String> {
    parse_module_known(input, known).map_err(|error| {
        if simple::is_simple(input) {
            with_the_rest(error, input, known)
        } else {
            error
        }
    })
}

/// One error, with the source line shown below it.
struct Entry {
    text: String,
    place: Place,
}

#[derive(Clone, PartialEq)]
enum Place {
    /// Counted from 1.
    Line(usize),
    Rule(String),
    Unknown,
}

fn entries(error: &str) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    for line in error.lines() {
        match entries.last_mut() {
            Some(entry) if line.starts_with("  ") => {
                entry.text.push('\n');
                entry.text.push_str(line);
            }
            _ => entries.push(Entry {
                text: line.to_string(),
                place: place(line),
            }),
        }
    }
    entries
}

fn place(error: &str) -> Place {
    let head = error.split(':').next().unwrap_or_default();
    if let Some(line) = head.strip_prefix("line ").and_then(|n| n.parse().ok()) {
        return Place::Line(line);
    }
    if head.is_empty() || head.contains(|c: char| c.is_whitespace() || c == '.' || c == '`') {
        return Place::Unknown;
    }
    Place::Rule(head.to_string())
}

/// `place` with a rule written out from another (`rule__step`, `rule_2`) as
/// the rule the user wrote.
fn written(place: Place, blocks: &[Block]) -> Place {
    let Place::Rule(name) = place else {
        return place;
    };
    let is_rule = |name: &str| blocks.iter().any(|b| b.rule && b.names[0] == name);
    let whole = name.split("__").next().unwrap_or(&name);
    Place::Rule(match whole.rsplit_once('_') {
        Some((rule, n))
            if !is_rule(whole) && !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) =>
        {
            rule.to_string()
        }
        _ => whole.to_string(),
    })
}

/// `error` without the errors that say again what one before them says. A file
/// written out from another repeats some of its lines, and so their errors.
/// `source` is the file as the user wrote it.
pub(crate) fn distinct(error: String, source: &str) -> String {
    let blocks = blocks(source);
    let mut seen: Vec<Place> = Vec::new();
    let mut kept: Vec<String> = Vec::new();
    for entry in entries(&error) {
        let place = written(entry.place, &blocks);
        if kept.is_empty() || (place != Place::Unknown && !seen.contains(&place)) {
            kept.push(entry.text);
        }
        seen.push(place);
    }
    kept.join("\n")
}

/// A top-level line and the indented lines below it: its lines, counted from
/// 0, the names it brings, and every name in it.
struct Block {
    lines: std::ops::Range<usize>,
    names: Vec<String>,
    /// Holds a rule, whose name is the only one it brings.
    rule: bool,
    mentions: BTreeSet<String>,
}

fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|word| !word.is_empty())
        .map(String::from)
}

fn blocks(source: &str) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    for (index, raw) in source.lines().enumerate() {
        let text = simple::strip_comment(raw);
        if text.trim().is_empty() {
            continue;
        }
        let top = !text.starts_with(' ') && !text.starts_with('\t');
        if top || blocks.is_empty() {
            let head = text.split(['(', '[']).next().unwrap_or(text);
            let names: Vec<String> = match head.strip_prefix("type ") {
                // Its values are names too.
                Some(_) => words(text).skip(1).collect(),
                None if head.starts_with("from ") => words(text).skip(1).collect(),
                None => words(head).last().into_iter().collect(),
            };
            blocks.push(Block {
                lines: index..index,
                rule: names.len() == 1 && text.contains('('),
                names,
                mentions: BTreeSet::new(),
            });
        }
        if let Some(block) = blocks.last_mut() {
            block.lines.end = index + 1;
            block.mentions.extend(words(text));
        }
    }
    blocks
}

fn with_the_rest(error: String, input: &str, known: &[AnswerRange]) -> String {
    let blocks = blocks(input);
    let read_entries = |error: &str| -> Vec<Entry> {
        entries(error)
            .into_iter()
            .map(|entry| Entry {
                place: written(entry.place, &blocks),
                text: entry.text,
            })
            .collect()
    };
    // The blocks that name each name, and the block of each rule.
    let mut mentioned: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut rules: HashMap<&str, usize> = HashMap::new();
    for (index, block) in blocks.iter().enumerate() {
        for name in &block.mentions {
            mentioned.entry(name).or_default().push(index);
        }
        if block.rule {
            rules.entry(&block.names[0]).or_insert(index);
        }
    }
    let mut found = read_entries(&error);
    let mut removed = vec![false; blocks.len()];
    // Errors before this one have had their blocks removed.
    let mut read = 0;
    for _ in 0..MAX_ROUNDS {
        let mut gone: Vec<usize> = Vec::new();
        for entry in &found[read..] {
            let index = match &entry.place {
                Place::Line(line) => blocks
                    .iter()
                    .position(|block| block.lines.contains(&line.saturating_sub(1))),
                Place::Rule(rule) => rules.get(rule.as_str()).copied(),
                Place::Unknown => None,
            };
            if let Some(index) = index
                && !removed[index]
            {
                removed[index] = true;
                gone.push(index);
            }
        }
        read = found.len();
        if gone.is_empty() {
            break;
        }
        // What needs a missing block would fail for that alone.
        while let Some(index) = gone.pop() {
            for name in &blocks[index].names {
                for &user in mentioned.get(name.as_str()).into_iter().flatten() {
                    if !removed[user] {
                        removed[user] = true;
                        gone.push(user);
                    }
                }
            }
        }
        let mut left_out = vec![false; input.lines().count()];
        for (block, _) in blocks.iter().zip(&removed).filter(|(_, gone)| **gone) {
            left_out[block.lines.clone()].fill(true);
        }
        let rest: Vec<&str> = input
            .lines()
            .zip(&left_out)
            .map(|(line, gone)| if *gone { "" } else { line })
            .collect();
        if !blocks.iter().zip(&removed).any(|(_, gone)| !gone) {
            break;
        }
        let Err(error) = parse_module_known(&rest.join("\n"), known) else {
            break;
        };
        // An error with no place may come from what is left out.
        let more = read_entries(&error).into_iter().filter(|entry| {
            entry.place != Place::Unknown && !found.iter().any(|old| old.place == entry.place)
        });
        let more: Vec<Entry> = more.collect();
        found.extend(more);
    }
    // In the order of the file.
    found.sort_by_key(|entry| match &entry.place {
        Place::Line(line) => *line,
        Place::Rule(rule) => rules
            .get(rule.as_str())
            .map_or(usize::MAX, |&index| blocks[index].lines.start + 1),
        Place::Unknown => usize::MAX,
    });
    let texts: Vec<String> = found.into_iter().map(|entry| entry.text).collect();
    texts.join("\n")
}

#[cfg(test)]
mod tests {
    fn lines(source: &str) -> Vec<String> {
        crate::parse_module(source)
            .unwrap_err()
            .lines()
            .filter(|line| !line.starts_with("  "))
            .map(|line| line.split(':').next().unwrap().to_string())
            .collect()
    }

    #[test]
    fn a_file_with_types_or_lists_shows_every_mistake() {
        let types = "type Tier = basic | gold\n\nrate(tier: Tier)\n  tier is basic => 0\n  else -> 5\n\nfee(x)\n  need x <= 10\n  return x\n\ntwice(x)\n  else -> x * 2\n";
        assert_eq!(lines(types), ["line 4", "line 9", "twice"]);
        let lists = "total(prices[3])\n  need prices <= 100\n  else => sum(prices)\n\nfee(x)\n  need x <= 10\n  return x\n";
        assert_eq!(lines(lists), ["line 3", "line 7"]);
        let repeat = "grow(money, years)\n  need money <= 1000\n  need years <= 5\n  repeat years times\n    money => money * 2\n  else -> money\n\nfee(x)\n  need x <= 10\n  return x\n";
        assert_eq!(lines(repeat).last().unwrap(), "line 10");
    }

    #[test]
    fn what_needs_a_wrong_rule_is_not_blamed() {
        // `half` bounds `x`; without it, `twice` would seem to overflow.
        let source = "half(x)\n  need x <= 10\n  return x / 2\n\ntwice(x)\n  need x <= 10\n  else -> half(x) * 2000000000\n\nlast(x)\n  need x <= 10\n  else -> twice(x) + 4000000000\n";
        assert_eq!(lines(source), ["line 3"]);
    }

    #[test]
    fn rules_whose_names_end_in_a_number_are_told_apart() {
        let source = "type T = a1 | b1\n\ntax_2024(x)\n  need x <= 10\n  else -> x * 4000000000\n\ntax_2025(x)\n  need x <= 10\n  else -> x * 3000000000\n\nk(t: T)\n  t is a1 -> 1\n  else -> 2\n";
        assert_eq!(lines(source).len(), 2);
    }

    #[test]
    fn a_long_chain_of_calls_is_left_out_at_once() {
        let mut source: String = (0..3000)
            .map(|k| format!("f{k}(x)\n  need x <= 10\n  else -> f{}(x)\n\n", k + 1))
            .collect();
        source += "f3000(x)\n  need x <= 10\n  return x\n";
        assert_eq!(lines(&source), ["line 12003"]);
    }

    #[test]
    fn one_mistake_shows_once() {
        let source = "total(prices[3])\n  need prices <= 4000000000\n  else -> sum(prices) * 2\n";
        assert_eq!(lines(source).len(), 1);
    }
}
