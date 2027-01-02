//! Runs the code as JavaScript does, with its `number`s. An input the proof
//! finds is shown only after the code itself was run with it; this also checks
//! that the code was translated right.

use std::fmt;

use crate::LIMIT;
use crate::code::{Arith, Expr, Function, Kind, Order, Step};
use crate::translate::{Code, Found};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    Number(f64),
    Boolean(bool),
    Nothing,
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // -0 and 0 are the same number to everything that is read.
            Value::Number(value) => write!(f, "{}", value + 0.0),
            Value::Boolean(value) => write!(f, "{value}"),
            Value::Nothing => write!(f, "undefined"),
        }
    }
}

/// How a run ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ran {
    Answer(Value),
    Throws,
}

/// A call the function that was run made itself.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub name: String,
    pub inputs: Vec<Value>,
    pub answer: Value,
}

enum Stop {
    Throws,
    /// The code is not what the translation took it for.
    Wrong(String),
}

type Run<T> = Result<T, Stop>;

/// Runs `function` of the file numbered `file`.
pub(crate) fn run(
    code: &mut Code,
    file: usize,
    function: &Function,
    inputs: &[Value],
) -> Result<(Ran, Vec<Call>), String> {
    let mut runner = Runner {
        code,
        file,
        locals: Vec::new(),
        depth: 0,
        calls: Vec::new(),
    };
    let ran = match runner.function(file, function, inputs.to_vec()) {
        Ok(value) => Ran::Answer(value),
        Err(Stop::Throws) => Ran::Throws,
        Err(Stop::Wrong(message)) => return Err(message),
    };
    Ok((ran, runner.calls))
}

struct Runner<'a> {
    code: &'a mut Code,
    file: usize,
    locals: Vec<(String, Value)>,
    depth: usize,
    calls: Vec<Call>,
}

fn wrong<T>(what: &str) -> Run<T> {
    Err(Stop::Wrong(what.to_string()))
}

impl Runner<'_> {
    fn function(&mut self, file: usize, function: &Function, inputs: Vec<Value>) -> Run<Value> {
        let names = function.params.iter().map(|(name, _)| name.clone());
        let locals = names.zip(inputs).collect();
        let outer = (
            std::mem::replace(&mut self.locals, locals),
            std::mem::replace(&mut self.file, file),
        );
        self.depth += 1;
        let answer = self.steps(&function.steps);
        self.depth -= 1;
        (self.locals, self.file) = outer;
        Ok(answer?.unwrap_or(Value::Nothing))
    }

    fn steps(&mut self, steps: &[Step]) -> Run<Option<Value>> {
        let outside = self.locals.len();
        let mut answer = None;
        for step in steps {
            match step {
                Step::Const { name, value, .. } => {
                    let value = self.expr(value)?;
                    self.locals.push((name.clone(), value));
                }
                Step::If {
                    condition,
                    then,
                    other,
                    ..
                } => {
                    let taken = if self.truth(condition)? { then } else { other };
                    answer = self.steps(taken)?;
                }
                Step::Return(value) => answer = Some(self.expr(value)?),
                Step::Throw => return Err(Stop::Throws),
                Step::Call(call) => {
                    self.expr(call)?;
                }
            }
            if answer.is_some() {
                break;
            }
        }
        self.locals.truncate(outside);
        Ok(answer)
    }

    fn number(&mut self, expr: &Expr) -> Run<f64> {
        match self.expr(expr)? {
            Value::Number(value) => Ok(value),
            _ => wrong("a number was expected"),
        }
    }

    fn truth(&mut self, expr: &Expr) -> Run<bool> {
        match self.expr(expr)? {
            Value::Boolean(value) => Ok(value),
            _ => wrong("a condition was expected"),
        }
    }

    fn expr(&mut self, expr: &Expr) -> Run<Value> {
        Ok(match &expr.kind {
            Kind::Number(value) => Value::Number(*value as f64),
            Kind::Boolean(value) => Value::Boolean(*value),
            Kind::Name(name) => {
                let local = self.locals.iter().rev().find(|(known, _)| known == name);
                match local {
                    Some((_, value)) => *value,
                    None => self.constant(name, expr.line)?,
                }
            }
            Kind::Negative(value) => Value::Number(-self.number(value)?),
            Kind::Not(value) => Value::Boolean(!self.truth(value)?),
            Kind::Arith(op, left, right) => {
                let (left, right) = (self.number(left)?, self.number(right)?);
                Value::Number(match op {
                    Arith::Add => left + right,
                    Arith::Sub => left - right,
                    Arith::Mul => left * right,
                    Arith::Rem => left % right,
                })
            }
            Kind::Divide { up, left, right } => {
                let share = self.number(left)? / self.number(right)?;
                Value::Number(if *up { share.ceil() } else { share.floor() })
            }
            Kind::Compare(order, left, right) => {
                Value::Boolean(match (order, self.expr(left)?, self.expr(right)?) {
                    (Order::Eq, left, right) => left == right,
                    (Order::Ne, left, right) => left != right,
                    (order, Value::Number(left), Value::Number(right)) => match order {
                        Order::Lt => left < right,
                        Order::Le => left <= right,
                        Order::Gt => left > right,
                        _ => left >= right,
                    },
                    _ => return wrong("two numbers were expected"),
                })
            }
            Kind::And(left, right) => Value::Boolean(self.truth(left)? && self.truth(right)?),
            Kind::Or(left, right) => Value::Boolean(self.truth(left)? || self.truth(right)?),
            Kind::If(condition, then, other) => {
                if self.truth(condition)? {
                    self.expr(then)?
                } else {
                    self.expr(other)?
                }
            }
            Kind::Pick { most, items } => {
                let mut picked = if *most {
                    f64::NEG_INFINITY
                } else {
                    f64::INFINITY
                };
                for item in items {
                    let value = self.number(item)?;
                    // `Math.min` and `Math.max` answer NaN if any value is NaN.
                    picked = if picked.is_nan() || value.is_nan() {
                        f64::NAN
                    } else if *most {
                        picked.max(value)
                    } else {
                        picked.min(value)
                    };
                }
                Value::Number(picked)
            }
            Kind::IsWhole { safe, value } => {
                let value = self.number(value)?;
                let whole = value.is_finite() && value.fract() == 0.0;
                Value::Boolean(whole && (!safe || value.abs() <= LIMIT as f64))
            }
            Kind::Call(name, args) => {
                let inputs = args
                    .iter()
                    .map(|arg| self.expr(arg))
                    .collect::<Run<Vec<_>>>()?;
                let found = self.code.find(self.file, name, expr.line);
                let Ok(Found::Function(file, function)) = found else {
                    return wrong("a function was expected");
                };
                let answer = self.function(file, &function, inputs.clone())?;
                if self.depth == 1 {
                    let call = Call {
                        name: name.clone(),
                        inputs,
                        answer,
                    };
                    if !self.calls.contains(&call) {
                        self.calls.push(call);
                    }
                }
                answer
            }
        })
    }

    fn constant(&mut self, name: &str, line: usize) -> Run<Value> {
        let Ok(Found::Const(file, value)) = self.code.find(self.file, name, line) else {
            return wrong("a constant was expected");
        };
        let outer = (
            std::mem::take(&mut self.locals),
            std::mem::replace(&mut self.file, file),
        );
        self.depth += 1;
        let value = self.expr(&value);
        self.depth -= 1;
        (self.locals, self.file) = outer;
        value
    }
}
