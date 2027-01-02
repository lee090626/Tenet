//! What the code computes, as a graph in which equal values are one node.

use std::collections::HashMap;

/// A value in a [`Graph`].
pub type Id = usize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Op {
    Add,
    Sub,
    Mul,
    /// Rounds down. Only for a left side of 0 or more and a right side of 1 or more.
    Div,
    /// The remainder, with the sign of the left side.
    Rem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cmp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl Cmp {
    pub(crate) fn negated(self) -> Self {
        match self {
            Cmp::Eq => Cmp::Ne,
            Cmp::Ne => Cmp::Eq,
            Cmp::Lt => Cmp::Ge,
            Cmp::Le => Cmp::Gt,
            Cmp::Gt => Cmp::Le,
            Cmp::Ge => Cmp::Lt,
        }
    }

    /// The comparison with its sides exchanged.
    pub(crate) fn mirrored(self) -> Self {
        match self {
            Cmp::Lt => Cmp::Gt,
            Cmp::Le => Cmp::Ge,
            Cmp::Gt => Cmp::Lt,
            Cmp::Ge => Cmp::Le,
            same => same,
        }
    }

    pub(crate) fn holds(self, left: i64, right: i64) -> bool {
        match self {
            Cmp::Eq => left == right,
            Cmp::Ne => left != right,
            Cmp::Lt => left < right,
            Cmp::Le => left <= right,
            Cmp::Gt => left > right,
            Cmp::Ge => left >= right,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Node {
    Input(usize),
    Num(i64),
    Bool(bool),
    Arith(Op, Id, Id),
    /// Two numbers compared. A number written in the code stands on the right.
    Compare(Cmp, Id, Id),
    And(Id, Id),
    Or(Id, Id),
    /// A condition, and the value of each branch: both numbers or both conditions.
    If(Id, Id, Id),
}

impl Node {
    /// The values this one is made from. They come before it in the graph.
    pub(crate) fn parts(self) -> Vec<Id> {
        match self {
            Node::Input(_) | Node::Num(_) | Node::Bool(_) => Vec::new(),
            Node::Arith(_, a, b) | Node::Compare(_, a, b) | Node::And(a, b) | Node::Or(a, b) => {
                vec![a, b]
            }
            Node::If(a, b, c) => vec![a, b, c],
        }
    }
}

/// Where in the source something stands. The reader gives the file its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Site {
    pub file: usize,
    pub line: usize,
}

/// What an operation needs for the language to compute it exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Need {
    /// The result stays within the limit of [`Graph::new`].
    Within(Op, Id, Id),
    /// The left side of a division is 0 or more.
    NotNegative(Id),
    /// The right side of a division is 1 or more.
    Positive(Id),
    /// The right side of a remainder is not 0.
    NotZero(Id),
}

/// A `need` where it arises: under which conditions, and after which refusals.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Obligation {
    pub path: Vec<Id>,
    pub need: Need,
    pub site: Site,
    /// The refusals of its part of the graph that come before it.
    pub first: usize,
    pub seen: usize,
}

/// The code refuses its input when it gets here (`path`) and `accepts` is false.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Refusal {
    pub path: Vec<Id>,
    pub accepts: Id,
}

/// A part of the graph that runs on its own: see [`Graph::begin`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    pub(crate) first: usize,
    pub(crate) end: usize,
    pub(crate) whole: (usize, usize),
}

pub struct Graph {
    /// The largest number, and minus the smallest, the language computes exactly.
    pub(crate) limit: i64,
    pub(crate) nodes: Vec<Node>,
    known: HashMap<Node, Id>,
    /// Each input's name, and whether it is a condition.
    pub(crate) inputs: Vec<(String, bool)>,
    path: Vec<Id>,
    first: usize,
    first_whole: usize,
    pub(crate) refusals: Vec<Refusal>,
    pub(crate) obligations: Vec<Obligation>,
    /// Inputs the code is known to refuse when they are not whole, and where.
    pub(crate) whole: Vec<(Vec<Id>, usize)>,
}

impl Graph {
    /// A graph for a language that computes whole numbers from `-limit` to
    /// `limit` exactly. Inputs are numbers in that range.
    pub fn new(limit: i64) -> Self {
        Self {
            limit,
            nodes: Vec::new(),
            known: HashMap::new(),
            inputs: Vec::new(),
            path: Vec::new(),
            first: 0,
            first_whole: 0,
            refusals: Vec::new(),
            obligations: Vec::new(),
            whole: Vec::new(),
        }
    }

    pub fn limit(&self) -> i64 {
        self.limit
    }

    /// Starts a part that runs on its own, such as another version of the
    /// code: what one part refuses says nothing about the others.
    pub fn begin(&mut self) {
        self.first = self.refusals.len();
        self.first_whole = self.whole.len();
    }

    /// The part since the last [`Graph::begin`].
    pub fn mark(&self) -> Mark {
        Mark {
            first: self.first,
            end: self.refusals.len(),
            whole: (self.first_whole, self.whole.len()),
        }
    }

    /// The conditions under which the code being read runs.
    pub fn path(&self) -> Vec<Id> {
        self.path.clone()
    }

    pub fn enter(&mut self, condition: Id) {
        self.path.push(condition);
    }

    pub fn leave(&mut self) {
        self.path.pop();
    }

    /// The code goes on only if `accepts` holds, and refuses the input if not.
    pub fn accept(&mut self, accepts: Id) {
        self.refusals.push(Refusal {
            path: self.path.clone(),
            accepts,
        });
    }

    /// From here on `value` is known to be whole, as the code went another way
    /// if it was not. Every value here is whole; this says the code checks it.
    pub fn note_whole(&mut self, value: Id) {
        if let Node::Input(input) = self.nodes[value] {
            self.whole.push((self.path.clone(), input));
        }
    }

    pub fn node(&self, id: Id) -> Node {
        self.nodes[id]
    }

    pub fn size(&self) -> usize {
        self.nodes.len() + self.obligations.len()
    }

    fn add(&mut self, node: Node) -> Id {
        *self.known.entry(node).or_insert_with(|| {
            self.nodes.push(node);
            self.nodes.len() - 1
        })
    }

    /// An operation whose needs the caller states or has met.
    pub(crate) fn raw(&mut self, op: Op, left: Id, right: Id) -> Id {
        if let (Node::Num(a), Node::Num(b), Op::Div) = (self.nodes[left], self.nodes[right], op)
            && a >= 0
            && b >= 1
        {
            return self.number(a / b);
        }
        self.add(Node::Arith(op, left, right))
    }

    pub fn input(&mut self, name: &str, condition: bool) -> Id {
        self.inputs.push((name.to_string(), condition));
        self.add(Node::Input(self.inputs.len() - 1))
    }

    pub fn number(&mut self, value: i64) -> Id {
        self.add(Node::Num(value))
    }

    pub fn truth(&mut self, value: bool) -> Id {
        self.add(Node::Bool(value))
    }

    fn need(&mut self, need: Need, site: Site) {
        self.obligations.push(Obligation {
            path: self.path.clone(),
            need,
            site,
            first: self.first,
            seen: self.refusals.len(),
        });
    }

    /// `left op right` for `+`, `-` and `*`, which must stay within the limit.
    pub fn arith(&mut self, op: Op, left: Id, right: Id, site: Site) -> Id {
        if let (Node::Num(a), Node::Num(b)) = (self.nodes[left], self.nodes[right]) {
            let (a, b) = (i128::from(a), i128::from(b));
            let value = match op {
                Op::Add => Some(a + b),
                Op::Sub => Some(a - b),
                Op::Mul => Some(a * b),
                Op::Div | Op::Rem => None,
            };
            if let Some(value) = value.filter(|value| value.abs() <= i128::from(self.limit)) {
                return self.number(value as i64);
            }
        }
        self.need(Need::Within(op, left, right), site);
        self.add(Node::Arith(op, left, right))
    }

    /// `left / right` rounded down, or up.
    pub fn divide(&mut self, left: Id, right: Id, up: bool, site: Site) -> Id {
        self.need(Need::NotNegative(left), site);
        self.need(Need::Positive(right), site);
        if let (Node::Num(a), Node::Num(b)) = (self.nodes[left], self.nodes[right])
            && a >= 0
            && b >= 1
        {
            return self.number(a / b + i64::from(up && a % b != 0));
        }
        let quotient = self.add(Node::Arith(Op::Div, left, right));
        if !up {
            return quotient;
        }
        let (zero, one) = (self.number(0), self.number(1));
        let rest = self.add(Node::Arith(Op::Rem, left, right));
        let exact = self.compare(Cmp::Eq, rest, zero);
        let more = self.add(Node::Arith(Op::Add, quotient, one));
        self.choose(exact, quotient, more)
    }

    pub fn remainder(&mut self, left: Id, right: Id, site: Site) -> Id {
        self.need(Need::NotZero(right), site);
        if let (Node::Num(a), Node::Num(b)) = (self.nodes[left], self.nodes[right])
            && b != 0
        {
            return self.number(a % b);
        }
        self.add(Node::Arith(Op::Rem, left, right))
    }

    pub fn compare(&mut self, cmp: Cmp, left: Id, right: Id) -> Id {
        match (self.nodes[left], self.nodes[right]) {
            (Node::Num(a), Node::Num(b)) => self.truth(cmp.holds(a, b)),
            (Node::Num(_), _) => self.add(Node::Compare(cmp.mirrored(), right, left)),
            _ => self.add(Node::Compare(cmp, left, right)),
        }
    }

    pub fn not(&mut self, value: Id) -> Id {
        match self.nodes[value] {
            Node::Bool(known) => self.truth(!known),
            Node::Compare(cmp, left, right) => self.add(Node::Compare(cmp.negated(), left, right)),
            Node::And(left, right) => {
                let (left, right) = (self.not(left), self.not(right));
                self.or(left, right)
            }
            Node::Or(left, right) => {
                let (left, right) = (self.not(left), self.not(right));
                self.and(left, right)
            }
            _ => {
                let (no, yes) = (self.truth(false), self.truth(true));
                self.choose(value, no, yes)
            }
        }
    }

    pub fn and(&mut self, left: Id, right: Id) -> Id {
        match (self.nodes[left], self.nodes[right]) {
            (Node::Bool(true), _) => right,
            (_, Node::Bool(true)) => left,
            (Node::Bool(false), _) | (_, Node::Bool(false)) => self.truth(false),
            _ if left == right => left,
            _ => self.add(Node::And(left, right)),
        }
    }

    pub fn or(&mut self, left: Id, right: Id) -> Id {
        match (self.nodes[left], self.nodes[right]) {
            (Node::Bool(false), _) => right,
            (_, Node::Bool(false)) => left,
            (Node::Bool(true), _) | (_, Node::Bool(true)) => self.truth(true),
            _ if left == right => left,
            _ => self.add(Node::Or(left, right)),
        }
    }

    /// `then` where `condition` holds, and `other` elsewhere.
    pub fn choose(&mut self, condition: Id, then: Id, other: Id) -> Id {
        match self.nodes[condition] {
            Node::Bool(true) => then,
            Node::Bool(false) => other,
            _ if then == other => then,
            _ => match (self.nodes[then], self.nodes[other]) {
                (Node::Bool(true), Node::Bool(false)) => condition,
                _ => self.add(Node::If(condition, then, other)),
            },
        }
    }

    /// Whether two conditions are both true or both false.
    pub fn same_truth(&mut self, left: Id, right: Id) -> Id {
        let other = self.not(right);
        self.choose(left, right, other)
    }

    /// Whether the part `mark` accepts the input.
    pub fn accepts(&mut self, mark: Mark) -> Id {
        let mut all = self.truth(true);
        for index in mark.first..mark.end {
            let refusal = self.refusals[index].clone();
            let fact = self.under(&refusal.path, refusal.accepts);
            all = self.and(all, fact);
        }
        all
    }

    /// `fact` where every condition of `path` holds, and true elsewhere.
    pub(crate) fn under(&mut self, path: &[Id], fact: Id) -> Id {
        path.iter().rev().fold(fact, |fact, condition| {
            let skipped = self.not(*condition);
            self.or(skipped, fact)
        })
    }

    /// The value of `id` for `inputs`, as the proof reads it. `None` where the
    /// arithmetic is not exact.
    pub fn evaluate(&self, id: Id, inputs: &[i64]) -> Option<i64> {
        // Every node comes after the ones it is made from.
        let mut values = Vec::with_capacity(id + 1);
        for id in 0..=id {
            let value = self.step(id, inputs, &|part| values[part]);
            values.push(value);
        }
        values[id]
    }

    /// The value of one node, given those of the nodes it is made from.
    pub(crate) fn step(
        &self,
        id: Id,
        inputs: &[i64],
        get: &dyn Fn(Id) -> Option<i64>,
    ) -> Option<i64> {
        Some(match self.nodes[id] {
            Node::Input(input) => *inputs.get(input)?,
            Node::Num(value) => value,
            Node::Bool(value) => i64::from(value),
            Node::Arith(op, left, right) => {
                let (left, right) = (get(left)?, get(right)?);
                let value = match op {
                    Op::Add => left.checked_add(right)?,
                    Op::Sub => left.checked_sub(right)?,
                    Op::Mul => left.checked_mul(right)?,
                    Op::Div if left < 0 || right < 1 => return None,
                    Op::Div => left / right,
                    Op::Rem => left.checked_rem(right)?,
                };
                (value.unsigned_abs() <= self.limit.unsigned_abs()).then_some(value)?
            }
            Node::Compare(cmp, left, right) => i64::from(cmp.holds(get(left)?, get(right)?)),
            Node::And(left, right) => match get(left)? {
                0 => 0,
                _ => get(right)?,
            },
            Node::Or(left, right) => match get(left)? {
                0 => get(right)?,
                _ => 1,
            },
            Node::If(condition, then, other) => match get(condition)? {
                0 => get(other)?,
                _ => get(then)?,
            },
        })
    }
}
