//! The TypeScript this crate reads, with everything else already refused.

use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

/// Code that cannot be read, where it stands, and what to write instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub file: PathBuf,
    pub line: usize,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ty {
    Number,
    Boolean,
    /// Answers nothing: a helper that only throws.
    Nothing,
}

impl Ty {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Ty::Number => "number",
            Ty::Boolean => "boolean",
            Ty::Nothing => "void",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Arith {
    Add,
    Sub,
    Mul,
    Rem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Order {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Expr {
    pub line: usize,
    pub kind: Kind,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Kind {
    Number(i64),
    Boolean(bool),
    Name(String),
    Negative(Box<Expr>),
    Not(Box<Expr>),
    Arith(Arith, Box<Expr>, Box<Expr>),
    /// `Math.floor(a / b)`, or `Math.ceil(a / b)` when `up`.
    Divide {
        up: bool,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Compare(Order, Box<Expr>, Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    /// `Math.min(...)`, or `Math.max(...)` when `most`.
    Pick {
        most: bool,
        items: Vec<Expr>,
    },
    /// `Number.isInteger(x)` or `Number.isSafeInteger(x)`.
    IsWhole {
        safe: bool,
        value: Box<Expr>,
    },
    Call(String, Vec<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Step {
    Const {
        name: String,
        ty: Option<Ty>,
        value: Expr,
    },
    If {
        line: usize,
        condition: Expr,
        then: Vec<Step>,
        other: Vec<Step>,
    },
    Return(Expr),
    Throw,
    /// A helper called for what it throws.
    Call(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Function {
    pub name: String,
    pub line: usize,
    pub params: Vec<(String, Ty)>,
    pub answer: Option<Ty>,
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Item {
    Function(Rc<Function>),
    Const(Expr),
    /// Named in another file: its path, and its name there.
    Import(PathBuf, String),
    /// Read only when something uses it, so that is when it is a problem.
    Unread(Problem),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct File {
    pub path: PathBuf,
    /// Everything named at the top of the file.
    pub items: HashMap<String, Item>,
    /// Each exported name and its name in the file, in order.
    pub exports: Vec<(String, String)>,
    /// `export * from` lines.
    pub exports_all: Vec<Problem>,
}
