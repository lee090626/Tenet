//! Checks `example` lines against the proven rules.

use std::fs;

use axiom_ami::Expr;
use axiom_parser::{Contract, DeclarationKind, Example, split_items, value_text};

use crate::{
    Proven, answer_text, any_length_answers, check_input_count, check_requires, js,
    parse_input_value, repeat_answer, scalar_input, unscale,
};

/// The most steps a `repeat` example may take: `need` may allow far more than
/// can be run one by one while a build waits.
const MAX_EXAMPLE_STEPS: u64 = 1_000_000;

/// The examples of a one-rule file (`tenet check`/`build FILE`). `proven` is
/// the candidate already built, if one is.
pub(crate) fn check_file(
    path: &str,
    contract: &Contract,
    proven: Option<&Expr>,
) -> Result<(), String> {
    let source =
        fs::read_to_string(path).map_err(|error| format!("cannot read {path}: {error}"))?;
    let proven = |contract: &Contract| match proven {
        Some(candidate) => Ok(candidate.clone()),
        None => axiom_synth::synthesize(contract),
    };
    let wrong = check(path, &source, &[contract], &proven)?;
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(wrong.join("\n"))
    }
}

/// One message for each example of `source` that does not hold. `contracts`
/// are the rules of that file.
pub(crate) fn check(
    path: &str,
    source: &str,
    contracts: &[&Contract],
    proven: &Proven<'_>,
) -> Result<Vec<String>, String> {
    let examples = axiom_parser::examples(source).map_err(|error| format!("{path}: {error}"))?;
    Ok(examples
        .iter()
        .filter_map(|example| {
            let problem = match check_one(example, contracts, proven) {
                Ok(None) => return None,
                Ok(Some(answer)) => format!("{}, but the rule answers {answer}", example.text),
                Err(error) if error.contains(js::REQUIRES_VIOLATED) => format!(
                    "example {}: the rule does not accept these inputs (see its `need` lines)",
                    example.call
                ),
                Err(error) => format!("example {}: {error}", example.call),
            };
            Some(format!("{path}: line {}: {problem}", example.line))
        })
        .collect())
}

/// `None` when the example holds, else the rule's answer.
fn check_one(
    example: &Example,
    contracts: &[&Contract],
    proven: &Proven<'_>,
) -> Result<Option<String>, String> {
    let target = match &example.field {
        Some(field) => format!("{}__{}", example.rule, field.replace('.', "__")),
        None => example.rule.clone(),
    };
    let core = contracts
        .iter()
        .find(|c| c.list.as_ref().is_some_and(|rule| rule.name == target));
    if let Some(core) = core {
        return check_list(example, core, contracts, proven);
    }
    let step = contracts
        .iter()
        .find(|c| c.repeat.as_ref().is_some_and(|rule| rule.name == target));
    if let Some(step) = step {
        let rule = step.repeat.as_ref().expect("found by its repeat rule");
        let start = contracts
            .iter()
            .find(|c| c.name == rule.start)
            .ok_or_else(|| format!("missing start rule {}", rule.start))?;
        let inputs = scalar_inputs(example, start)?;
        check_requires(start, &inputs)?;
        if inputs[rule.count] > MAX_EXAMPLE_STEPS {
            return Err(format!(
                "an example may repeat at most {MAX_EXAMPLE_STEPS} times; use a smaller number"
            ));
        }
        let answer = repeat_answer(start, step, &inputs, proven)?;
        return compare(step, &example.answer, answer);
    }
    // The rules another rule is made of are not rules the user wrote.
    let helper = |name: &str| {
        contracts.iter().any(|c| {
            c.list
                .as_ref()
                .is_some_and(|rule| rule.items.iter().any(|item| item == name))
                || c.repeat.as_ref().is_some_and(|rule| rule.start == name)
        })
    };
    let plain = contracts.iter().find(|c| {
        c.name == target && c.kind == DeclarationKind::Contract && !helper(c.name.as_str())
    });
    let Some(contract) = plain else {
        let prefix = format!("{}__", example.rule);
        let record =
            example.field.is_none() && contracts.iter().any(|c| c.name.starts_with(&prefix));
        return Err(if record {
            format!(
                "`{}` answers a record: name a field, as in `example {}(...).field is ...`",
                example.rule, example.rule
            )
        } else if example.field.is_some() {
            format!("`{}` has no such answer field", example.rule)
        } else {
            "an example of this kind of rule cannot be checked yet".to_string()
        });
    };
    let inputs = scalar_inputs(example, contract)?;
    check_requires(contract, &inputs)?;
    let bits = if contract.wide { 64 } else { 32 };
    let answer = proven(contract)?.try_eval_bits(&inputs, bits)?;
    compare(contract, &example.answer, answer)
}

/// `yes`/`no` and `true`/`false` as the 1 and 0 a rule takes.
fn yes_no(token: &str) -> Option<&'static str> {
    match token {
        "yes" | "true" => Some("1"),
        "no" | "false" => Some("0"),
        _ => None,
    }
}

fn list_items(token: &str) -> Option<Vec<&str>> {
    Some(split_items(token.strip_prefix('[')?.strip_suffix(']')?))
}

/// The inputs of a rule without lists of any length. A list may stand for
/// the items of a fixed list (`prices[3]` is `prices_1` to `prices_3`).
fn scalar_inputs(example: &Example, contract: &Contract) -> Result<Vec<u64>, String> {
    let params = &contract.params;
    let mut tokens: Vec<&str> = Vec::new();
    for input in &example.inputs {
        let Some(items) = list_items(input) else {
            tokens.push(input);
            continue;
        };
        let at = tokens.len();
        let list = params.get(at).and_then(|p| p.name.strip_suffix("_1"));
        let fits = list.is_some_and(|list| {
            let is_item = |k: usize| {
                params
                    .get(at + k)
                    .is_some_and(|p| p.name == format!("{list}_{}", k + 1))
            };
            (0..items.len()).all(is_item) && !is_item(items.len())
        });
        if !fits {
            return Err(format!("`{input}` does not fit a list input of this rule"));
        }
        tokens.extend(items);
    }
    check_input_count(&example.rule, params.len(), tokens.len())?;
    tokens
        .iter()
        .zip(params)
        .map(|(token, param)| input_value(contract, param, token))
        .collect()
}

fn input_value(
    contract: &Contract,
    param: &axiom_parser::Param,
    token: &str,
) -> Result<u64, String> {
    match yes_no(token) {
        Some(bit) if contract.choice_of(&param.name).is_none() => {
            // `yes` is 1, which is 1.00 in a rule with decimals.
            scalar_input(contract, param, bit)
        }
        _ => scalar_input(contract, param, token),
    }
}

fn check_list(
    example: &Example,
    core: &Contract,
    contracts: &[&Contract],
    proven: &Proven<'_>,
) -> Result<Option<String>, String> {
    let rule = core.list.as_ref().expect("core of a list rule");
    check_input_count(&example.rule, rule.params.len(), example.inputs.len())?;
    let inputs = example
        .inputs
        .iter()
        .zip(&rule.params)
        .map(|(input, (name, list))| {
            let tokens = match (list, list_items(input)) {
                (true, Some(items)) => items,
                (false, None) => vec![input.as_str()],
                (true, None) => return Err(format!("{name}: write a list as [1,2,3]")),
                (false, Some(_)) => return Err(format!("{name} is not a list")),
            };
            // The core has no input of a list's name, only of its type.
            let param = axiom_parser::Param {
                name: name.clone(),
                ty: core.params[0].ty.clone(),
            };
            tokens
                .iter()
                .map(|token| input_value(core, &param, token))
                .collect()
        })
        .collect::<Result<Vec<Vec<u64>>, String>>()?;
    let all: Vec<Contract> = contracts.iter().map(|c| (*c).clone()).collect();
    let answers = any_length_answers(&all, core, &inputs, proven)?;
    if !rule.each {
        return compare(core, &example.answer, answers[0]);
    }
    let expected = list_items(&example.answer)
        .ok_or_else(|| unreadable(&example.answer, "this rule answers a list, as in [1,2,3]"))?;
    let expected = expected
        .iter()
        .map(|token| answer_value(core, token))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((!expected
        .iter()
        .copied()
        .eq(answers.iter().copied().map(Some)))
    .then(|| {
        let shown: Vec<String> = answers.iter().map(|&a| answer_text(core, a)).collect();
        format!("[{}]", shown.join(", "))
    }))
}

fn compare(contract: &Contract, expected: &str, answer: u64) -> Result<Option<String>, String> {
    Ok((answer_value(contract, expected)? != Some(answer)).then(|| answer_text(contract, answer)))
}

fn unreadable(answer: &str, why: &str) -> String {
    format!("cannot read the answer `{answer}`: {why}")
}

/// The written answer as this rule's answer: `None` for a text the rule
/// never answers.
fn answer_value(contract: &Contract, token: &str) -> Result<Option<u64>, String> {
    let text = token.strip_prefix('"').and_then(|t| t.strip_suffix('"'));
    if !contract.labels.is_empty() {
        let text =
            text.ok_or_else(|| unreadable(token, "this rule answers texts, written in quotes"))?;
        let at = contract.labels.iter().position(|label| label == text);
        return Ok(at.map(|at| at as u64));
    }
    if let Some(choice) = &contract.answer_choice {
        return choice
            .values
            .iter()
            .position(|v| v == token || value_text(v) == token)
            .map(|at| Some(at as u64))
            .ok_or_else(|| {
                let why = format!(
                    "this rule answers `{}` ({})",
                    choice.name,
                    choice.values.join(", ")
                );
                unreadable(token, &why)
            });
    }
    let number = match yes_no(token) {
        Some(bit) => bit.to_string(),
        None => unscale(token, contract.decimals).map_err(|e| unreadable(token, &e))?,
    };
    parse_input_value(&number, &contract.return_type, contract.wide)
        .map(Some)
        .map_err(|e| unreadable(token, &e))
}
