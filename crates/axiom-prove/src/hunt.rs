//! Looks for an input that breaks a claim at the places where the code changes
//! its answer.
//!
//! Mistakes hide where a comparison turns: at the pay where the tax rate
//! changes. Trying inputs at random seldom lands there, as that pay is itself
//! computed from several inputs. So this moves one input until a comparison is
//! about to turn, then another input for another comparison, and so on.

use crate::graph::{Graph, Id, Node};

/// How many comparisons one walk moves to before it starts somewhere new.
const STEPS: usize = 6;
/// How often a walk tries to bring the two sides of a comparison next to each
/// other, which one input alone seldom does: pay moves by hours at a time.
const CLOSER: usize = 400;

/// A comparison: its sides, and the inputs they are computed from.
struct Turn {
    left: Id,
    right: Id,
    inputs: Vec<usize>,
}

pub(crate) struct Hunt<'a> {
    graph: &'a Graph,
    ranges: &'a [(i128, i128)],
    facts: &'a [Id],
    claim: Id,
    /// The nodes the facts and the claim are made from, each after its parts.
    nodes: Vec<Id>,
    /// The comparisons of computed values.
    turns: Vec<Turn>,
    /// The numbers written in the code.
    numbers: Vec<i64>,
    values: Vec<Option<i64>>,
    /// How many more values may be computed.
    left: usize,
    /// xorshift state: fixed, so a run repeats exactly.
    random: u64,
}

/// The inputs that `all` are computed from.
fn inputs_of(graph: &Graph, all: [Id; 2]) -> Vec<usize> {
    let mut seen = vec![false; graph.nodes.len()];
    let mut inputs = Vec::new();
    let mut rest = all.to_vec();
    while let Some(id) = rest.pop() {
        if std::mem::replace(&mut seen[id], true) {
            continue;
        }
        if let Node::Input(input) = graph.nodes[id] {
            inputs.push(input);
        }
        rest.extend(graph.nodes[id].parts());
    }
    inputs
}

impl<'a> Hunt<'a> {
    pub(crate) fn new(
        graph: &'a Graph,
        ranges: &'a [(i128, i128)],
        facts: &'a [Id],
        claim: Id,
    ) -> Self {
        let mut used = vec![false; graph.nodes.len()];
        for id in facts.iter().chain([&claim]) {
            used[*id] = true;
        }
        let (mut turns, mut numbers) = (Vec::new(), vec![0, 1]);
        for id in (0..graph.nodes.len()).rev() {
            if !used[id] {
                continue;
            }
            match graph.nodes[id] {
                Node::Num(number) => numbers.push(number),
                // A limit on an input itself is an end of its range.
                Node::Compare(_, left, right)
                    if matches!(graph.nodes[left], Node::Input(_))
                        && matches!(graph.nodes[right], Node::Num(_)) => {}
                Node::Compare(_, left, right) => turns.push(Turn {
                    left,
                    right,
                    inputs: inputs_of(graph, [left, right]),
                }),
                _ => {}
            }
            for part in graph.nodes[id].parts() {
                used[part] = true;
            }
        }
        Self {
            graph,
            ranges,
            facts,
            claim,
            nodes: (0..used.len()).filter(|id| used[*id]).collect(),
            turns,
            numbers,
            values: vec![None; graph.nodes.len()],
            left: 0,
            random: 0x9E37_79B9_7F4A_7C15,
        }
    }

    /// An accepted input for which the claim is false. A `patient` search also
    /// looks where several comparisons are about to turn at once, which takes
    /// many more tries for each place.
    pub(crate) fn run(&mut self, work: usize, patient: bool) -> Option<Vec<i64>> {
        if self.ranges.iter().any(|(low, high)| low > high) {
            return None;
        }
        self.left = work;
        while self.left > 0 {
            let mut inputs = self.pick();
            if self.breaks(&inputs) {
                return Some(self.simpler(inputs));
            }
            let patient = patient && self.below(2) == 0;
            for _ in 0..STEPS {
                if self.turns.is_empty() || inputs.is_empty() {
                    break;
                }
                let turn = self.below(self.turns.len());
                let Some(moved) = self.any(&self.turns[turn].inputs.clone()) else {
                    continue;
                };
                let found = if patient {
                    self.closer(&mut inputs, turn)
                } else {
                    let found = self.turning(&mut inputs, moved, turn);
                    found.map(|(before, after)| (moved, before, after))
                };
                let Some((moved, before, after)) = found else {
                    continue;
                };
                for value in [before, after] {
                    inputs[moved] = value;
                    if self.breaks(&inputs) {
                        return Some(self.simpler(inputs));
                    }
                }
                if self.below(2) == 0 {
                    inputs[moved] = before;
                }
            }
        }
        None
    }

    fn next(&mut self) -> u64 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        self.random
    }

    fn below(&mut self, end: usize) -> usize {
        (self.next() % end.max(1) as u64) as usize
    }

    fn any(&mut self, all: &[usize]) -> Option<usize> {
        let index = self.below(all.len());
        all.get(index).copied()
    }

    /// Moves the inputs of a comparison until its sides are at most 1 apart.
    /// Answers the last input moved, and its values around the turn.
    fn closer(&mut self, inputs: &mut [i64], turn: usize) -> Option<(usize, i64, i64)> {
        let (left, right) = (self.turns[turn].left, self.turns[turn].right);
        let own = self.turns[turn].inputs.clone();
        for _ in 0..CLOSER {
            let other = self.any(&own)?;
            let (low, high) = self.ranges[other];
            inputs[other] = (low + i128::from(self.next()) % (high - low + 1)) as i64;
            let moved = self.any(&own)?;
            let Some((before, after)) = self.turning(inputs, moved, turn) else {
                continue;
            };
            for value in [before, after] {
                inputs[moved] = value;
                self.compute(inputs);
                if let (Some(left), Some(right)) = (self.values[left], self.values[right])
                    && left.abs_diff(right) <= 1
                    && self.facts.iter().all(|fact| self.values[*fact] == Some(1))
                {
                    return Some((moved, value, value));
                }
            }
        }
        None
    }

    fn pick(&mut self) -> Vec<i64> {
        let mut inputs: Vec<i64> = Vec::with_capacity(self.ranges.len());
        for index in 0..self.ranges.len() {
            let (low, high) = self.ranges[index];
            let beside = self.below(3) as i128 - 1;
            let value = match self.below(5) {
                0 | 1 => low + i128::from(self.next()) % (high - low + 1),
                2 => {
                    let number = self.below(self.numbers.len());
                    i128::from(self.numbers[number]) + beside
                }
                3 if !inputs.is_empty() => i128::from(inputs[self.below(inputs.len())]) + beside,
                _ => [low, high][self.below(2)],
            };
            // Ranges lie within the limit, which is an `i64`.
            inputs.push(value.clamp(low, high) as i64);
        }
        inputs
    }

    fn compute(&mut self, inputs: &[i64]) {
        self.left = self.left.saturating_sub(self.nodes.len().max(1));
        for id in &self.nodes {
            let value = self.graph.step(*id, inputs, &|part| self.values[part]);
            self.values[*id] = value;
        }
    }

    /// Whether the input is accepted and the claim false for it.
    fn breaks(&mut self, inputs: &[i64]) -> bool {
        self.compute(inputs);
        self.values[self.claim] == Some(0)
            && self.facts.iter().all(|fact| self.values[*fact] == Some(1))
    }

    /// Two neighbouring values of input `moved` between which the comparison of
    /// `turn` changes, if it is not the same at both ends of its range.
    fn turning(&mut self, inputs: &mut [i64], moved: usize, turn: usize) -> Option<(i64, i64)> {
        let (left, right) = (self.turns[turn].left, self.turns[turn].right);
        let (low, high) = self.ranges[moved];
        let strict = self.below(2) == 0;
        let mut side = |this: &mut Self, value: i64| {
            inputs[moved] = value;
            this.compute(inputs);
            let (left, right) = (this.values[left]?, this.values[right]?);
            Some(if strict { left < right } else { left <= right })
        };
        let (mut low, mut high) = (low as i64, high as i64);
        let first = side(self, low)?;
        if side(self, high)? == first {
            return None;
        }
        while high - low > 1 {
            let middle = low + (high - low) / 2;
            if side(self, middle)? == first {
                low = middle;
            } else {
                high = middle;
            }
        }
        Some((low, high))
    }

    /// Each input as near to 0 as halving finds while the claim stays false,
    /// so the example shown is easy to follow.
    fn simpler(&mut self, mut inputs: Vec<i64>) -> Vec<i64> {
        for _ in 0..4 {
            let before = inputs.clone();
            for index in 0..inputs.len() {
                let (low, high) = self.ranges[index];
                let mut near = 0.clamp(low, high) as i64;
                let mut far = inputs[index];
                inputs[index] = near;
                if self.breaks(&inputs) {
                    continue;
                }
                while near.abs_diff(far) > 1 {
                    let middle = near + (far - near) / 2;
                    inputs[index] = middle;
                    if self.breaks(&inputs) {
                        far = middle;
                    } else {
                        near = middle;
                    }
                }
                inputs[index] = far;
            }
            if inputs == before {
                break;
            }
        }
        inputs
    }
}
