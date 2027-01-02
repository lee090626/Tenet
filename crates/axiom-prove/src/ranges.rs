//! Which numbers a value can be, worked out without Z3. Most arithmetic is
//! shown to be exact this way.

use std::collections::HashMap;

use crate::graph::{Cmp, Graph, Id, Need, Node, Op};

/// The least and the largest number a value can be.
pub(crate) type Range = (i128, i128);

pub(crate) struct Ranges<'a> {
    graph: &'a Graph,
    /// What the facts say of a value, beside what it is computed from.
    told: HashMap<Id, Range>,
    found: HashMap<Id, Range>,
}

impl<'a> Ranges<'a> {
    /// The ranges where each of `facts` holds.
    pub(crate) fn new(graph: &'a Graph, facts: &[Id]) -> Self {
        let mut ranges = Self {
            graph,
            told: HashMap::new(),
            found: HashMap::new(),
        };
        for fact in facts {
            ranges.learn(*fact);
        }
        ranges
    }

    fn everything(&self) -> Range {
        let limit = i128::from(self.graph.limit);
        (-limit, limit)
    }

    fn learn(&mut self, fact: Id) {
        match self.graph.nodes[fact] {
            Node::And(left, right) => {
                self.learn(left);
                self.learn(right);
            }
            Node::Compare(cmp, left, right) => {
                if let Node::Num(number) = self.graph.nodes[right] {
                    self.narrow(left, cmp, i128::from(number));
                }
            }
            _ => {}
        }
    }

    fn narrow(&mut self, value: Id, cmp: Cmp, number: i128) {
        // `input + 1 <= 300` says the same of `input` itself.
        if let Node::Arith(op @ (Op::Add | Op::Sub), left, right) = self.graph.nodes[value]
            && let Node::Num(other) = self.graph.nodes[right]
        {
            let other = i128::from(other);
            let moved = number + if op == Op::Add { -other } else { other };
            self.narrow(left, cmp, moved);
        }
        let everything = self.everything();
        let range = self.told.entry(value).or_insert(everything);
        match cmp {
            Cmp::Lt => range.1 = range.1.min(number - 1),
            Cmp::Le => range.1 = range.1.min(number),
            Cmp::Gt => range.0 = range.0.max(number + 1),
            Cmp::Ge => range.0 = range.0.max(number),
            Cmp::Eq => *range = (range.0.max(number), range.1.min(number)),
            Cmp::Ne => {}
        }
    }

    /// The range of a branch, where `condition` is `holds`. `Math.max(x, 0)` is
    /// `x >= 0 ? x : 0`: its first branch is never below 0, though `x` may be.
    fn taken(&mut self, condition: Id, branch: Id, holds: bool) -> Range {
        let (low, high) = self.of(branch);
        let Node::Compare(cmp, left, right) = self.graph.nodes[condition] else {
            return (low, high);
        };
        let cmp = if holds { cmp } else { cmp.negated() };
        let (cmp, limit) = if left == branch {
            (cmp, self.of(right))
        } else if right == branch {
            (cmp.mirrored(), self.of(left))
        } else {
            return (low, high);
        };
        match cmp {
            Cmp::Lt => (low, high.min(limit.1 - 1)),
            Cmp::Le => (low, high.min(limit.1)),
            Cmp::Gt => (low.max(limit.0 + 1), high),
            Cmp::Ge => (low.max(limit.0), high),
            Cmp::Eq => (low.max(limit.0), high.min(limit.1)),
            Cmp::Ne => (low, high),
        }
    }

    pub(crate) fn of(&mut self, id: Id) -> Range {
        if let Some(range) = self.found.get(&id) {
            return *range;
        }
        let computed = match self.graph.nodes[id] {
            Node::Num(value) => (value.into(), value.into()),
            Node::Arith(op, left, right) => {
                let (left, right) = (self.of(left), self.of(right));
                arith(op, left, right)
            }
            Node::If(condition, then, other) => {
                let (then, other) = (
                    self.taken(condition, then, true),
                    self.taken(condition, other, false),
                );
                (then.0.min(other.0), then.1.max(other.1))
            }
            _ => self.everything(),
        };
        // A result past the limit is a need of its own, which fails first.
        let told = self.told.get(&id).copied();
        let told = told.unwrap_or_else(|| self.everything());
        let range = (computed.0.max(told.0), computed.1.min(told.1));
        self.found.insert(id, range);
        range
    }

    /// Whether `need` is met by every number its parts can be.
    pub(crate) fn meet(&mut self, need: Need) -> bool {
        match need {
            Need::Within(op, left, right) => {
                let (low, high) = arith(op, self.of(left), self.of(right));
                let (least, most) = self.everything();
                low >= least && high <= most
            }
            Need::NotNegative(value) => self.of(value).0 >= 0,
            Need::Positive(value) => self.of(value).0 >= 1,
            Need::NotZero(value) => {
                let (low, high) = self.of(value);
                low > 0 || high < 0
            }
        }
    }
}

/// The range of `left op right`. Ranges stay far below what `i128` holds:
/// every value is within the limit, which is an `i64`.
fn arith(op: Op, left: Range, right: Range) -> Range {
    match op {
        Op::Add => (left.0 + right.0, left.1 + right.1),
        Op::Sub => (left.0 - right.1, left.1 - right.0),
        Op::Mul => {
            let ends = [
                left.0 * right.0,
                left.0 * right.1,
                left.1 * right.0,
                left.1 * right.1,
            ];
            ends.iter().fold((ends[0], ends[0]), |range, end| {
                (range.0.min(*end), range.1.max(*end))
            })
        }
        // Needs of their own keep the left side at 0 or more, the right at 1 or more.
        Op::Div => (
            left.0.max(0) / right.1.max(1),
            left.1.max(0) / right.0.max(1),
        ),
        Op::Rem => {
            let most = right.0.abs().max(right.1.abs()) - 1;
            (left.0.min(0).max(-most), left.1.max(0).min(most))
        }
    }
}
