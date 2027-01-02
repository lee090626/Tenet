//! A graph as the contract `axiom-verify` checks.

use std::collections::HashMap;

use axiom_parser::{
    BinaryOp, Contract, DeclarationKind, MAX_EXPR_DEPTH, MAX_EXPR_NODES, Param, SpecExpr, Type,
};

use crate::graph::{Cmp, Graph, Id, Node, Op};

/// An input of the contract that is always 0. `axiom-verify` gives a number
/// written in a contract the type of what it meets; in an `if` with a number in
/// both branches it meets nothing, so there `n` is written `zero + n`.
const ZERO: &str = "zero";

fn input(index: usize) -> String {
    format!("input{index}")
}

fn binary(op: BinaryOp, left: SpecExpr, right: SpecExpr) -> SpecExpr {
    SpecExpr::Binary(op, Box::new(left), Box::new(right))
}

fn number(value: i64) -> SpecExpr {
    let size = SpecExpr::Number(value.unsigned_abs());
    if value < 0 {
        binary(BinaryOp::SubWrap, SpecExpr::Number(0), size)
    } else {
        size
    }
}

/// "`claim` holds for every input for which each of `facts` holds." Each input
/// lies in the range given for it. The inputs of the contract are those of the
/// graph, and then [`ZERO`].
pub(crate) fn contract(
    graph: &Graph,
    ranges: &[(i128, i128)],
    facts: &[Id],
    claim: Id,
) -> Result<Contract, String> {
    let mut sizes = HashMap::new();
    let (mut nodes, mut depth) = (0usize, 0);
    for id in facts.iter().chain([&claim]) {
        let (size, height) = measure(graph, *id, &mut sizes);
        nodes = nodes.saturating_add(size);
        depth = depth.max(height);
    }
    if nodes > MAX_EXPR_NODES || depth > MAX_EXPR_DEPTH {
        return Err(format!(
            "it is too large once the functions it calls are written out in place ({nodes} parts, {depth} levels; the most is {MAX_EXPR_NODES} parts, {MAX_EXPR_DEPTH} levels); split the policy, or call each function fewer times"
        ));
    }
    let mut params = Vec::with_capacity(graph.inputs.len() + 1);
    let mut requires = Vec::new();
    let mut limit = |name: &str, op, value: i128| -> Result<(), String> {
        let value = i64::try_from(value).map_err(|_| "a limit is out of range".to_string())?;
        requires.push(binary(op, SpecExpr::Ident(name.into()), number(value)));
        Ok(())
    };
    for (index, (_, condition)) in graph.inputs.iter().enumerate() {
        let name = input(index);
        if !condition {
            limit(&name, BinaryOp::Ge, ranges[index].0)?;
            limit(&name, BinaryOp::Le, ranges[index].1)?;
        }
        params.push(Param {
            name,
            ty: if *condition { Type::Bool } else { Type::I32 },
        });
    }
    limit(ZERO, BinaryOp::Ge, 0)?;
    limit(ZERO, BinaryOp::Le, 0)?;
    params.push(Param {
        name: ZERO.into(),
        ty: Type::I32,
    });
    for fact in facts {
        requires.push(expr(graph, *fact));
    }
    let mut contract = Contract::new(
        DeclarationKind::Contract,
        false,
        "policy".into(),
        params,
        Type::Bool,
    );
    contract.requires = requires;
    contract.ensures = vec![binary(
        BinaryOp::Eq,
        SpecExpr::Ident("result".into()),
        expr(graph, claim),
    )];
    contract.wide = true;
    Ok(contract)
}

/// How many parts `id` has when written out as a tree, and how many levels.
fn measure(graph: &Graph, id: Id, done: &mut HashMap<Id, (usize, usize)>) -> (usize, usize) {
    if let Some(known) = done.get(&id) {
        return *known;
    }
    let (mut size, mut height) = (1usize, 0);
    for child in graph.nodes[id].parts() {
        let (parts, levels) = measure(graph, child, done);
        size = size.saturating_add(parts);
        height = height.max(levels);
    }
    done.insert(id, (size, height + 1));
    (size, height + 1)
}

fn expr(graph: &Graph, id: Id) -> SpecExpr {
    let go = |id| expr(graph, id);
    match graph.nodes[id] {
        Node::Input(index) => SpecExpr::Ident(input(index)),
        Node::Num(value) => number(value),
        Node::Bool(value) => SpecExpr::Bool(value),
        Node::Arith(op, left, right) => {
            let op = match op {
                Op::Add => BinaryOp::AddWrap,
                Op::Sub => BinaryOp::SubWrap,
                Op::Mul => BinaryOp::MulWrap,
                Op::Div => BinaryOp::Div,
                Op::Rem => BinaryOp::Rem,
            };
            // Two written numbers meet only each other.
            if matches!(graph.nodes[left], Node::Num(_)) {
                binary(op, typed(graph, left), go(right))
            } else {
                binary(op, go(left), go(right))
            }
        }
        Node::Compare(cmp, left, right) => {
            let op = match cmp {
                Cmp::Eq => BinaryOp::Eq,
                Cmp::Ne => BinaryOp::Ne,
                Cmp::Lt => BinaryOp::Lt,
                Cmp::Le => BinaryOp::Le,
                Cmp::Gt => BinaryOp::Gt,
                Cmp::Ge => BinaryOp::Ge,
            };
            binary(op, go(left), go(right))
        }
        Node::And(left, right) => binary(BinaryOp::And, go(left), go(right)),
        Node::Or(left, right) => binary(BinaryOp::Or, go(left), go(right)),
        Node::If(condition, then, other) => SpecExpr::If(
            Box::new(go(condition)),
            Box::new(typed(graph, then)),
            Box::new(typed(graph, other)),
        ),
    }
}

/// `id`, with the type of an input even where it is a written number.
fn typed(graph: &Graph, id: Id) -> SpecExpr {
    match graph.nodes[id] {
        Node::Num(value) => binary(
            BinaryOp::AddWrap,
            SpecExpr::Ident(ZERO.into()),
            number(value),
        ),
        _ => expr(graph, id),
    }
}
