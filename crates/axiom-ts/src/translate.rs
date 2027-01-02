//! Turns functions into the graph `axiom-prove` decides on, and its answers
//! back into the words of the code.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use axiom_prove::{Answer, Cmp, Decision, Graph, Id, Mark, Need, Op, Site, compare, decide};

use crate::LIMIT;
use crate::code::{Arith, Expr, File, Function, Item, Kind, Order, Problem, Step, Ty};
use crate::read;
use crate::run::{self, Call, Ran, Value};

/// Functions may call each other this deep.
const MAX_CALLS: usize = 50;
/// The most values and checks one policy may come to.
const MAX_SIZE: usize = 200_000;
/// The most steps and values read for one policy, counting a function again for
/// each call: a few functions that each call the one before twice come to many.
const MAX_READS: usize = 2_000_000;
/// Values are followed to what they are made from, call after call.
pub const STACK_BYTES: usize = 256 << 20;
/// How many files a name may pass through on its way.
const MAX_HOPS: usize = 32;

/// Reads a file: its text, or `None` if there is no such file.
type Load = Box<dyn Fn(&Path) -> Result<Option<String>, String>>;

/// The files of one version of the code, each read when something needs it.
pub struct Code {
    load: Load,
    files: Vec<(Rc<File>, String)>,
    known: HashMap<PathBuf, usize>,
}

/// A policy: an exported function of the policy file that answers `boolean`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    pub name: String,
    pub file: PathBuf,
    pub line: usize,
}

/// An input by name, as the code is given it.
#[derive(Debug, Clone, PartialEq)]
pub struct Input {
    pub name: String,
    pub value: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Holds,
    /// The policy answers `false` for these inputs: it was run with them.
    Broken {
        inputs: Vec<Input>,
        calls: Vec<Call>,
    },
    /// Some step is not computed exactly for these inputs, and what it does.
    Inexact {
        at: Problem,
        inputs: Vec<Input>,
    },
    NoInput,
    /// Neither proven nor broken, and why.
    Unknown(String),
    /// Code outside the part that is read.
    Unreadable(Problem),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub policy: Policy,
    pub verdict: Verdict,
    /// Inputs the code does not refuse when they have a fraction, or are past
    /// [`LIMIT`]. The verdict says nothing about those.
    pub fractions: Vec<String>,
    pub unbounded: Vec<String>,
}

/// What is different in a file the policies use, since another version of it.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// The file was not there before.
    NewFile,
    /// The policy file itself is not what it was.
    Policies,
    Removed(String),
    /// It took the first number of inputs, or those types, and now the second.
    Inputs {
        name: String,
        before: String,
        after: String,
    },
    Answer {
        name: String,
        inputs: Vec<Input>,
        before: Ran,
        after: Ran,
    },
    /// Not proven to be the same, and no input found that shows a difference.
    Unclear {
        name: String,
        reason: String,
    },
}

pub(crate) enum Found {
    Function(usize, Rc<Function>),
    Const(usize, Expr),
}

/// A policy, translated.
struct Prepared {
    graph: Graph,
    mark: Mark,
    leaves: Vec<(Vec<Id>, Id)>,
}

impl Code {
    pub fn new(load: impl Fn(&Path) -> Result<Option<String>, String> + 'static) -> Self {
        Self {
            load: Box::new(load),
            files: Vec::new(),
            known: HashMap::new(),
        }
    }

    /// The number of the file at `path`, or `None` if there is none.
    fn open(&mut self, path: &Path) -> Result<Option<usize>, Problem> {
        if let Some(known) = self.known.get(path) {
            return Ok(Some(*known));
        }
        let text = (self.load)(path).map_err(|message| Problem {
            file: path.to_path_buf(),
            line: 1,
            message,
        })?;
        let Some(text) = text else {
            return Ok(None);
        };
        let file = Rc::new(read::file(path, &text)?);
        self.files.push((file, text));
        self.known.insert(path.to_path_buf(), self.files.len() - 1);
        Ok(Some(self.files.len() - 1))
    }

    /// Opens what an import names: TypeScript lets it leave out `.ts`, or
    /// write the `.js` the file becomes.
    fn open_import(&mut self, path: &Path) -> Result<Option<usize>, Problem> {
        let text = path.to_string_lossy();
        let mut tries = Vec::new();
        if let Some(stem) = text.strip_suffix(".js") {
            tries.push(format!("{stem}.ts"));
        } else if let Some(stem) = text.strip_suffix(".mjs") {
            tries.push(format!("{stem}.mts"));
        }
        tries.push(text.to_string());
        if ![".ts", ".js", ".mts", ".mjs"]
            .iter()
            .any(|end| text.ends_with(end))
        {
            tries = vec![format!("{text}.ts"), format!("{text}/index.ts")];
        }
        for one in tries {
            if let Some(file) = self.open(Path::new(&one))? {
                return Ok(Some(file));
            }
        }
        Ok(None)
    }

    /// What `name` means at `line` of a file, outside its functions.
    pub(crate) fn find(&mut self, file: usize, name: &str, line: usize) -> Result<Found, Problem> {
        let problem = |message: String| Problem {
            file: PathBuf::new(),
            line,
            message,
        };
        let here = self.files[file].0.path.clone();
        let at = |mut one: Problem| {
            one.file.clone_from(&here);
            one
        };
        let (mut file, mut name) = (file, name.to_string());
        for _ in 0..MAX_HOPS {
            let read = Rc::clone(&self.files[file].0);
            let (path, outside) = match read.items.get(&name) {
                Some(Item::Function(function)) => {
                    return Ok(Found::Function(file, Rc::clone(function)));
                }
                Some(Item::Const(value)) => return Ok(Found::Const(file, value.clone())),
                Some(Item::Unread(problem)) => return Err(problem.clone()),
                Some(Item::Import(path, outside)) => (path, outside),
                None => {
                    return Err(at(problem(format!(
                        "`{name}` is not read: it is not a `const` or function of this file, nor imported from one"
                    ))));
                }
            };
            let Some(next) = self.open_import(path)? else {
                return Err(at(problem(format!(
                    "`{name}` comes from {}, which does not exist",
                    path.display()
                ))));
            };
            let other = Rc::clone(&self.files[next].0);
            let export = other.exports.iter().find(|(export, _)| export == outside);
            let Some((_, local)) = export else {
                return Err(other.exports_all.first().cloned().unwrap_or_else(|| {
                    at(problem(format!(
                        "{} does not export `{outside}`",
                        other.path.display()
                    )))
                }));
            };
            (file, name) = (next, local.clone());
        }
        Err(at(problem(format!("`{name}` is imported in a circle"))))
    }

    /// The policies of the file at `path`, in the order it exports them.
    pub fn policies(&mut self, path: &Path) -> Result<Vec<Policy>, Problem> {
        let problem = |message: &str| Problem {
            file: path.to_path_buf(),
            line: 1,
            message: message.into(),
        };
        let index = self
            .open(path)?
            .ok_or_else(|| problem("there is no such file"))?;
        let file = Rc::clone(&self.files[index].0);
        if let Some(all) = file.exports_all.first() {
            return Err(all.clone());
        }
        let mut policies = Vec::new();
        for (name, local) in &file.exports {
            let line = match file.items.get(local) {
                Some(Item::Function(function)) => function.line,
                Some(Item::Const(_)) => continue,
                Some(Item::Unread(problem)) => problem.line,
                _ => 1,
            };
            policies.push(Policy {
                name: name.clone(),
                file: path.to_path_buf(),
                line,
            });
        }
        if policies.is_empty() {
            return Err(problem(
                "it has no policy; write `export function name(...): boolean { return ...; }`",
            ));
        }
        Ok(policies)
    }

    /// Decides each policy. Each proof may take about `work_ms` milliseconds
    /// of work.
    pub fn prove(&mut self, policies: &[Policy], work_ms: u32) -> Result<Vec<Report>, String> {
        let prepared: Vec<_> = policies.iter().map(|policy| self.prepare(policy)).collect();
        let decided = at_once(prepared, |one| match one {
            Ok(mut one) => decide(&mut one.graph, one.mark, &one.leaves, work_ms).map(Ok),
            Err(problem) => Ok(Err(problem)),
        });
        policies
            .iter()
            .zip(decided)
            .map(|(policy, decided)| self.report(policy, decided))
            .collect()
    }

    fn policy(&mut self, policy: &Policy) -> Result<(usize, Rc<Function>), Problem> {
        let problem = |message: String| Problem {
            file: policy.file.clone(),
            line: policy.line,
            message,
        };
        let gone = || problem(format!("`{}` is not a function", policy.name));
        let file = self.open(&policy.file)?.ok_or_else(gone)?;
        let exports = &self.files[file].0.exports;
        let local = exports.iter().find(|(name, _)| *name == policy.name);
        let local = local.map(|(_, local)| local.clone()).ok_or_else(gone)?;
        match self.find(file, &local, policy.line)? {
            Found::Function(file, function) => Ok((file, function)),
            Found::Const(..) => Err(gone()),
        }
    }

    fn prepare(&mut self, policy: &Policy) -> Result<Prepared, Problem> {
        let (file, function) = self.policy(policy)?;
        let mut graph = Graph::new(LIMIT);
        let inputs = inputs_of(&mut graph, &function);
        let mut translator = Translator::new(self, &mut graph, file);
        let tree = translator.function(file, &function, inputs)?;
        let mut leaves = Vec::new();
        tree.leaves(&mut leaves);
        let claims = leaves
            .into_iter()
            .map(|(path, value)| match value {
                Val::Bool(claim) => Ok((path, claim)),
                _ => Err(Problem {
                    file: policy.file.clone(),
                    line: policy.line,
                    message: format!(
                        "`{}` is exported, so it is read as a policy, but it does not answer `boolean`; remove `export` if it only helps",
                        policy.name
                    ),
                }),
            })
            .collect::<Result<_, _>>()?;
        Ok(Prepared {
            mark: graph.mark(),
            graph,
            leaves: claims,
        })
    }

    fn report(
        &mut self,
        policy: &Policy,
        decided: Result<Result<Decision, Problem>, String>,
    ) -> Result<Report, String> {
        let mut report = Report {
            policy: policy.clone(),
            verdict: Verdict::NoInput,
            fractions: Vec::new(),
            unbounded: Vec::new(),
        };
        let decision = match decided {
            Ok(Ok(decision)) => decision,
            Ok(Err(problem)) => {
                report.verdict = Verdict::Unreadable(problem);
                return Ok(report);
            }
            Err(reason) => {
                report.verdict = Verdict::Unknown(reason);
                return Ok(report);
            }
        };
        let (file, function) = self.policy(policy).map_err(|problem| problem.message)?;
        let names = |inputs: &[usize]| {
            inputs
                .iter()
                .map(|input| function.params[*input].0.clone())
                .collect()
        };
        report.fractions = names(&decision.fractions);
        report.unbounded = names(&decision.unbounded);
        report.verdict = match decision.answer {
            Answer::Holds => Verdict::Holds,
            Answer::NoInput => Verdict::NoInput,
            Answer::Unknown(site, reason) => Verdict::Unknown(match site {
                Some(site) => format!(
                    "whether {}:{} is always computed exactly cannot be told: {reason}",
                    self.files[site.file].0.path.display(),
                    site.line
                ),
                None => reason,
            }),
            Answer::Inexact { need, site, inputs } => Verdict::Inexact {
                at: Problem {
                    file: self.files[site.file].0.path.clone(),
                    line: site.line,
                    message: unmet(need),
                },
                inputs: named(&function, &inputs),
            },
            Answer::Broken(found) => {
                let inputs = named(&function, &found);
                let values: Vec<Value> = inputs.iter().map(|input| input.value).collect();
                let (ran, calls) = run::run(self, file, &function, &values)?;
                if ran != Ran::Answer(Value::Boolean(false)) {
                    return Err(format!(
                        "{}:{}: Tenet read policy {} wrong: the proof says it is broken for {found:?}, but running it does not; please report this",
                        policy.file.display(),
                        policy.line,
                        policy.name
                    ));
                }
                Verdict::Broken { inputs, calls }
            }
        };
        Ok(report)
    }

    /// Runs the exported `name` of the file at `path` as JavaScript would, for
    /// inputs of the right number and types.
    pub fn run(&mut self, path: &Path, name: &str, inputs: &[Value]) -> Result<Ran, String> {
        let (file, function) = self
            .policy(&Policy {
                name: name.into(),
                file: path.to_path_buf(),
                line: 1,
            })
            .map_err(|problem| problem.message)?;
        Ok(run::run(self, file, &function, inputs)?.0)
    }

    /// What the proof takes the exported `name` of the file at `path` to
    /// answer for each of `all`: `None` where it takes it to throw.
    pub fn read_as(
        &mut self,
        path: &Path,
        name: &str,
        all: &[Vec<i64>],
    ) -> Result<Vec<Option<i64>>, String> {
        let policy = Policy {
            name: name.into(),
            file: path.to_path_buf(),
            line: 1,
        };
        let mut translate = || -> Result<_, Problem> {
            let (file, function) = self.policy(&policy)?;
            let mut graph = Graph::new(LIMIT);
            let inputs = inputs_of(&mut graph, &function);
            let answer = Translator::new(self, &mut graph, file).value(file, &function, inputs)?;
            let accepts = graph.accepts(graph.mark());
            Ok((graph, accepts, answer))
        };
        let (graph, accepts, answer) = translate().map_err(|problem| problem.message)?;
        let (Val::Num(answer) | Val::Bool(answer)) = answer else {
            return Err(format!("{name} answers nothing"));
        };
        all.iter()
            .map(|inputs| match graph.evaluate(accepts, inputs) {
                Some(1) => graph.evaluate(answer, inputs).map(Some),
                Some(_) => Some(None),
                None => None,
            })
            .collect::<Option<_>>()
            .ok_or_else(|| format!("{name} is not computed exactly for an input"))
    }

    /// What is different since `before` in the files these policies use. Call
    /// it after [`Code::prove`], which is what reads those files.
    pub fn changes(
        &mut self,
        before: &mut Code,
        policies: &Path,
        work_ms: u32,
    ) -> Result<Vec<(PathBuf, Change)>, String> {
        let text = |problem: Problem| {
            format!(
                "{}:{}: {}",
                problem.file.display(),
                problem.line,
                problem.message
            )
        };
        let paths: Vec<PathBuf> = self
            .files
            .iter()
            .map(|(file, _)| file.path.clone())
            .collect();
        let mut changes = Vec::new();
        let mut pairs = Vec::new();
        for (new, path) in paths.iter().enumerate() {
            let old = before.open(path).map_err(text)?;
            match old {
                None => changes.push((path.clone(), Change::NewFile)),
                Some(_) if path == policies => {}
                Some(old) => pairs.push((path, old, new)),
            }
            if path == policies && old.is_some_and(|old| before.files[old].1 != self.files[new].1) {
                changes.push((path.clone(), Change::Policies));
            }
        }
        // A function may call one in another file, so one changed file is
        // reason enough to compare them all.
        if (pairs.iter()).all(|(_, old, new)| before.files[*old].1 == self.files[*new].1) {
            return Ok(changes);
        }
        for (path, old, new) in pairs {
            let exports = self.files[new].0.exports.clone();
            for (name, _) in &before.files[old].0.exports.clone() {
                let found = if exports.iter().any(|(other, _)| other == name) {
                    self.change(before, path, name, work_ms)?
                } else {
                    vec![Change::Removed(name.clone())]
                };
                changes.extend(found.into_iter().map(|change| (path.clone(), change)));
            }
        }
        Ok(changes)
    }

    /// How one exported function differs from the one of that name before.
    fn change(
        &mut self,
        before: &mut Code,
        path: &Path,
        name: &str,
        work_ms: u32,
    ) -> Result<Vec<Change>, String> {
        let unclear = |reason: String| {
            vec![Change::Unclear {
                name: name.to_string(),
                reason,
            }]
        };
        let policy = Policy {
            name: name.to_string(),
            file: path.to_path_buf(),
            line: 1,
        };
        let constant = |code: &mut Code| {
            let file = code.open(path).ok().flatten()?;
            let exports = code.files[file].0.exports.clone();
            let (_, local) = exports.iter().find(|(export, _)| export == name)?;
            match code.find(file, local, 1) {
                Ok(Found::Const(_, value)) => Some(value.kind),
                _ => None,
            }
        };
        if let (Some(old), Some(new)) = (constant(before), constant(self)) {
            // The functions that use it show what the change does.
            return Ok(if old == new {
                Vec::new()
            } else {
                unclear("it is a `const` with another value".into())
            });
        }
        let (old, new) = match (before.policy(&policy), self.policy(&policy)) {
            (Ok(old), Ok(new)) => (old, new),
            (Err(problem), _) | (_, Err(problem)) => {
                return Ok(unclear(format!(
                    "cannot read {}:{}: {}",
                    problem.file.display(),
                    problem.line,
                    problem.message
                )));
            }
        };
        let types = |function: &Function| -> Vec<Ty> {
            function.params.iter().map(|(_, ty)| *ty).collect()
        };
        if types(&old.1) != types(&new.1) {
            let shown = |function: &Function| {
                let inputs: Vec<String> = (function.params.iter())
                    .map(|(name, ty)| format!("{name}: {}", ty.name()))
                    .collect();
                format!("({})", inputs.join(", "))
            };
            return Ok(vec![Change::Inputs {
                name: name.to_string(),
                before: shown(&old.1),
                after: shown(&new.1),
            }]);
        }
        let mut graph = Graph::new(LIMIT);
        let inputs = inputs_of(&mut graph, &new.1);
        let mut translate = |code: &mut Code, (file, function): &(usize, Rc<Function>)| {
            graph.begin();
            Translator::new(code, &mut graph, *file)
                .value(*file, function, inputs.clone())
                .map(|value| (graph.mark(), value))
        };
        let (one, two) = match (translate(before, &old), translate(self, &new)) {
            (Ok(one), Ok(two)) => (one, two),
            (Err(problem), _) | (_, Err(problem)) => {
                return Ok(unclear(format!(
                    "cannot read {}:{}: {}",
                    problem.file.display(),
                    problem.line,
                    problem.message
                )));
            }
        };
        let same = match (one.1, two.1) {
            (Val::Num(old), Val::Num(new)) => graph.compare(Cmp::Eq, old, new),
            (Val::Bool(old), Val::Bool(new)) => graph.same_truth(old, new),
            (Val::Nothing, Val::Nothing) => graph.truth(true),
            _ => return Ok(unclear("it answers another type".into())),
        };
        let comparison = match compare(&mut graph, one.0, two.0, same, work_ms) {
            Ok(comparison) => comparison,
            Err(reason) => return Ok(unclear(reason)),
        };
        let mut found = Vec::new();
        for inputs in &comparison.inputs {
            let inputs = named(&new.1, inputs);
            let values: Vec<Value> = inputs.iter().map(|input| input.value).collect();
            let (old, _) = run::run(before, old.0, &old.1, &values)?;
            let (new, _) = run::run(self, new.0, &new.1, &values)?;
            if old != new {
                found.push(Change::Answer {
                    name: name.to_string(),
                    inputs,
                    before: old,
                    after: new,
                });
            }
        }
        match comparison.unclear {
            Some(reason) if found.is_empty() => Ok(unclear(reason)),
            None if found.is_empty() && !comparison.inputs.is_empty() => {
                Ok(unclear("the input found does not show a difference".into()))
            }
            _ => Ok(found),
        }
    }
}

/// Runs `work` on each of `all`, on as many threads as the machine has.
fn at_once<T: Send, R: Send>(all: Vec<T>, work: impl Fn(T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(all.len());
    let next = AtomicUsize::new(0);
    let waiting: Vec<Mutex<Option<T>>> = all.into_iter().map(|one| Mutex::new(Some(one))).collect();
    let done: Vec<Mutex<Option<R>>> = waiting.iter().map(|_| Mutex::new(None)).collect();
    let run = || {
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(slot) = waiting.get(index) else {
                break;
            };
            let one = slot.lock().expect("no thread stops with the lock").take();
            let result = one.map(&work);
            *done[index].lock().expect("no thread stops with the lock") = result;
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..threads {
            let thread = std::thread::Builder::new().stack_size(STACK_BYTES);
            thread
                .spawn_scoped(scope, run)
                .expect("the system starts a thread");
        }
    });
    done.into_iter()
        .map(|slot| {
            slot.into_inner()
                .expect("no thread stops with the lock")
                .expect("each is worked on once")
        })
        .collect()
}

fn inputs_of(graph: &mut Graph, function: &Function) -> Vec<Val> {
    (function.params.iter())
        .map(|(name, ty)| match ty {
            Ty::Boolean => Val::Bool(graph.input(name, true)),
            _ => Val::Num(graph.input(name, false)),
        })
        .collect()
}

fn named(function: &Function, values: &[i64]) -> Vec<Input> {
    (function.params.iter().zip(values))
        .map(|((name, ty), value)| Input {
            name: name.clone(),
            value: match ty {
                Ty::Boolean => Value::Boolean(*value != 0),
                _ => Value::Number(*value as f64),
            },
        })
        .collect()
}

fn unmet(need: Need) -> String {
    match need {
        Need::Within(..) => format!(
            "this goes past {LIMIT}, where a `number` no longer counts exactly; refuse large inputs with `if (...) throw`"
        ),
        Need::NotNegative(_) => {
            "what is divided here goes below 0, which is not read yet; use `Math.max(..., 0)` or refuse the input".into()
        }
        Need::Positive(_) => {
            "what divides here is not always 1 or more; refuse the input with `if (...) throw`".into()
        }
        Need::NotZero(_) => "this divides by 0; refuse the input with `if (...) throw`".into(),
    }
}

/// A value while translating.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Val {
    Num(Id),
    Bool(Id),
    Nothing,
}

impl Val {
    fn ty(self) -> Ty {
        match self {
            Val::Num(_) => Ty::Number,
            Val::Bool(_) => Ty::Boolean,
            Val::Nothing => Ty::Nothing,
        }
    }
}

/// How the steps of a function end.
enum Tree {
    Answer(Vec<Id>, Val),
    Split(Id, Box<Tree>, Box<Tree>),
}

impl Tree {
    fn leaves(self, out: &mut Vec<(Vec<Id>, Val)>) {
        match self {
            Tree::Answer(path, value) => out.push((path, value)),
            Tree::Split(_, then, other) => {
                then.leaves(out);
                other.leaves(out);
            }
        }
    }

    /// The one value, or the two types if it has two.
    fn value(self, graph: &mut Graph) -> Result<Val, (Ty, Ty)> {
        match self {
            Tree::Answer(_, value) => Ok(value),
            Tree::Split(condition, then, other) => {
                let (then, other) = (then.value(graph)?, other.value(graph)?);
                match (then, other) {
                    (Val::Num(then), Val::Num(other)) => {
                        Ok(Val::Num(graph.choose(condition, then, other)))
                    }
                    (Val::Bool(then), Val::Bool(other)) => {
                        Ok(Val::Bool(graph.choose(condition, then, other)))
                    }
                    (Val::Nothing, Val::Nothing) => Ok(Val::Nothing),
                    _ => Err((then.ty(), other.ty())),
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Work<'a> {
    Step(&'a Step),
    /// The end of a block: forget the names it gave.
    Forget(usize),
}

type Read<T> = Result<T, Problem>;

struct Translator<'a> {
    code: &'a mut Code,
    graph: &'a mut Graph,
    file: usize,
    locals: Vec<(String, Val)>,
    /// The functions being read, from the outermost.
    calls: Vec<(usize, String)>,
    reads: usize,
}

impl<'a> Translator<'a> {
    fn new(code: &'a mut Code, graph: &'a mut Graph, file: usize) -> Self {
        Self {
            code,
            graph,
            file,
            locals: Vec::new(),
            calls: Vec::new(),
            reads: 0,
        }
    }

    fn problem(&self, line: usize, message: impl Into<String>) -> Problem {
        Problem {
            file: self.code.files[self.file].0.path.clone(),
            line,
            message: message.into(),
        }
    }

    fn site(&self, line: usize) -> Site {
        Site {
            file: self.file,
            line,
        }
    }

    fn function(&mut self, file: usize, function: &Function, inputs: Vec<Val>) -> Read<Tree> {
        let names = function.params.iter().map(|(name, _)| name.clone());
        let locals = names.zip(inputs).collect();
        let outer = (
            std::mem::replace(&mut self.locals, locals),
            std::mem::replace(&mut self.file, file),
        );
        self.calls.push((file, function.name.clone()));
        let work: Vec<Work<'_>> = function.steps.iter().map(Work::Step).collect();
        let tree = self.steps(&work, function);
        self.calls.pop();
        (self.locals, self.file) = outer;
        tree
    }

    /// The value a call of `function` gives.
    fn value(&mut self, file: usize, function: &Function, inputs: Vec<Val>) -> Read<Val> {
        let tree = self.function(file, function, inputs)?;
        tree.value(self.graph).map_err(|(one, two)| Problem {
            file: self.code.files[file].0.path.clone(),
            line: function.line,
            message: format!(
                "`{}` answers `{}` in one place and `{}` in another",
                function.name,
                one.name(),
                two.name()
            ),
        })
    }

    fn steps(&mut self, work: &[Work<'_>], function: &Function) -> Read<Tree> {
        for (index, one) in work.iter().enumerate() {
            self.count(function.line)?;
            let step = match one {
                Work::Forget(names) => {
                    self.locals.truncate(*names);
                    continue;
                }
                Work::Step(step) => *step,
            };
            match step {
                Step::Const { name, ty, value } => {
                    let line = value.line;
                    let value = self.expr(value)?;
                    self.fits(*ty, value, line, name)?;
                    if value == Val::Nothing {
                        return Err(self.problem(line, format!("`{name}` gets no value")));
                    }
                    self.locals.push((name.clone(), value));
                }
                Step::Return(value) => {
                    let line = value.line;
                    let value = self.expr(value)?;
                    self.fits(function.answer, value, line, &function.name)?;
                    return Ok(Tree::Answer(self.graph.path(), value));
                }
                Step::Call(call) => {
                    self.expr(call)?;
                }
                Step::Throw => {
                    let never = self.graph.truth(false);
                    self.graph.accept(never);
                    return Ok(Tree::Answer(self.graph.path(), Val::Nothing));
                }
                Step::If {
                    condition,
                    then,
                    other,
                    ..
                } => {
                    let taken = self.truth(condition)?;
                    let skipped = self.graph.not(taken);
                    if read::only_refuses(step) {
                        let names = self.locals.len();
                        if matches!(then.as_slice(), [Step::Throw]) {
                            self.graph.accept(skipped);
                        } else {
                            self.branch(taken, then, function)?;
                        }
                        self.branch(skipped, other, function)?;
                        self.locals.truncate(names);
                        if matches!(then.as_slice(), [Step::Throw]) {
                            self.whole(condition)?;
                        }
                        continue;
                    }
                    let names = self.locals.len();
                    let mut trees = Vec::with_capacity(2);
                    for (condition, steps) in [(taken, then), (skipped, other)] {
                        let mut rest: Vec<Work<'_>> = steps.iter().map(Work::Step).collect();
                        rest.push(Work::Forget(names));
                        rest.extend_from_slice(&work[index + 1..]);
                        self.graph.enter(condition);
                        if condition == skipped {
                            self.whole(step_condition(step))?;
                        }
                        trees.push(self.steps(&rest, function)?);
                        self.graph.leave();
                        self.locals.truncate(names);
                    }
                    let other = trees.pop().map(Box::new);
                    let then = trees.pop().map(Box::new);
                    return then
                        .zip(other)
                        .map(|(then, other)| Tree::Split(taken, then, other))
                        .ok_or_else(|| self.problem(function.line, "a branch was lost"));
                }
            }
        }
        match function.answer {
            Some(Ty::Nothing) | None if function.steps.iter().all(read::only_refuses) => {
                Ok(Tree::Answer(self.graph.path(), Val::Nothing))
            }
            _ => Err(self.problem(
                function.line,
                format!(
                    "`{}` can end without an answer; add a `return`",
                    function.name
                ),
            )),
        }
    }

    /// Steps that only refuse inputs, where `condition` holds.
    fn branch(&mut self, condition: Id, steps: &[Step], function: &Function) -> Read<()> {
        if steps.is_empty() {
            return Ok(());
        }
        self.graph.enter(condition);
        // They have no answer, so where they end is not where the function does.
        let refusing = Function {
            answer: None,
            steps: steps.to_vec(),
            ..function.clone()
        };
        let work: Vec<Work<'_>> = refusing.steps.iter().map(Work::Step).collect();
        self.steps(&work, &refusing)?;
        self.graph.leave();
        Ok(())
    }

    /// Where the code goes on after `if (condition) throw`, each
    /// `!Number.isInteger(x)` among its sides was false.
    fn whole(&mut self, condition: &Expr) -> Read<()> {
        match &condition.kind {
            Kind::Or(left, right) => {
                self.whole(left)?;
                self.whole(right)
            }
            Kind::Not(inner) => match &inner.kind {
                Kind::IsWhole { value, .. } if matches!(value.kind, Kind::Name(_)) => {
                    if let Val::Num(value) = self.expr(value)? {
                        self.graph.note_whole(value);
                    }
                    Ok(())
                }
                // `!(Number.isInteger(x) && x >= 0)`
                Kind::And(left, right) => {
                    for side in [left, right] {
                        let not = Expr {
                            line: side.line,
                            kind: Kind::Not(side.clone()),
                        };
                        self.whole(&not)?;
                    }
                    Ok(())
                }
                _ => Ok(()),
            },
            _ => Ok(()),
        }
    }

    fn fits(&self, ty: Option<Ty>, value: Val, line: usize, name: &str) -> Read<()> {
        match ty {
            Some(ty) if ty != value.ty() => Err(self.problem(
                line,
                format!(
                    "`{name}` is `{}`, but this is `{}`",
                    ty.name(),
                    value.ty().name()
                ),
            )),
            _ => Ok(()),
        }
    }

    fn number(&mut self, expr: &Expr) -> Read<Id> {
        match self.expr(expr)? {
            Val::Num(value) => Ok(value),
            other => Err(self.problem(
                expr.line,
                format!("a `{}` is used as a number here", other.ty().name()),
            )),
        }
    }

    fn truth(&mut self, expr: &Expr) -> Read<Id> {
        match self.expr(expr)? {
            Val::Bool(value) => Ok(value),
            Val::Num(_) => Err(self.problem(
                expr.line,
                "a number is used as true or false here; write `... !== 0`",
            )),
            Val::Nothing => Err(self.problem(expr.line, "this has no value")),
        }
    }

    /// Reads `expr`, which runs only where `condition` holds.
    fn where_true<T>(&mut self, condition: Id, read: impl FnOnce(&mut Self) -> Read<T>) -> Read<T> {
        self.graph.enter(condition);
        let value = read(self)?;
        self.graph.leave();
        Ok(value)
    }

    fn count(&mut self, line: usize) -> Read<()> {
        self.reads += 1;
        if self.reads > MAX_READS || self.graph.size() > MAX_SIZE {
            return Err(self.problem(
                line,
                "this comes to too many cases once the functions it calls are written out in place; call each function fewer times",
            ));
        }
        Ok(())
    }

    fn expr(&mut self, expr: &Expr) -> Read<Val> {
        self.count(expr.line)?;
        let site = self.site(expr.line);
        Ok(match &expr.kind {
            Kind::Number(value) => Val::Num(self.graph.number(*value)),
            Kind::Boolean(value) => Val::Bool(self.graph.truth(*value)),
            Kind::Name(name) => {
                let local = self.locals.iter().rev().find(|(known, _)| known == name);
                match local {
                    Some((_, value)) => *value,
                    None => self.constant(name, expr.line)?,
                }
            }
            Kind::Negative(value) => {
                let value = self.number(value)?;
                let zero = self.graph.number(0);
                Val::Num(self.graph.arith(Op::Sub, zero, value, site))
            }
            Kind::Not(value) => {
                let value = self.truth(value)?;
                Val::Bool(self.graph.not(value))
            }
            Kind::Arith(op, left, right) => {
                let (left, right) = (self.number(left)?, self.number(right)?);
                let op = match op {
                    Arith::Add => Op::Add,
                    Arith::Sub => Op::Sub,
                    Arith::Mul => Op::Mul,
                    Arith::Rem => return Ok(Val::Num(self.graph.remainder(left, right, site))),
                };
                Val::Num(self.graph.arith(op, left, right, site))
            }
            Kind::Divide { up, left, right } => {
                let (left, right) = (self.number(left)?, self.number(right)?);
                Val::Num(self.graph.divide(left, right, *up, site))
            }
            Kind::Compare(order, left, right) => {
                let cmp = match order {
                    Order::Eq => Cmp::Eq,
                    Order::Ne => Cmp::Ne,
                    Order::Lt => Cmp::Lt,
                    Order::Le => Cmp::Le,
                    Order::Gt => Cmp::Gt,
                    Order::Ge => Cmp::Ge,
                };
                match (self.expr(left)?, self.expr(right)?) {
                    (Val::Num(left), Val::Num(right)) => {
                        Val::Bool(self.graph.compare(cmp, left, right))
                    }
                    (Val::Bool(left), Val::Bool(right)) if cmp == Cmp::Eq => {
                        Val::Bool(self.graph.same_truth(left, right))
                    }
                    (Val::Bool(left), Val::Bool(right)) if cmp == Cmp::Ne => {
                        let same = self.graph.same_truth(left, right);
                        Val::Bool(self.graph.not(same))
                    }
                    (left, right) => {
                        return Err(self.problem(
                            expr.line,
                            format!(
                                "a `{}` is compared with a `{}` here",
                                left.ty().name(),
                                right.ty().name()
                            ),
                        ));
                    }
                }
            }
            Kind::And(left, right) => {
                let left = self.truth(left)?;
                let right = self.where_true(left, |this| this.truth(right))?;
                Val::Bool(self.graph.and(left, right))
            }
            Kind::Or(left, right) => {
                let left = self.truth(left)?;
                let skipped = self.graph.not(left);
                let right = self.where_true(skipped, |this| this.truth(right))?;
                Val::Bool(self.graph.or(left, right))
            }
            Kind::If(condition, then, other) => {
                let taken = self.truth(condition)?;
                let skipped = self.graph.not(taken);
                let then = self.where_true(taken, |this| this.expr(then))?;
                let other = self.where_true(skipped, |this| this.expr(other))?;
                let tree = Tree::Split(
                    taken,
                    Box::new(Tree::Answer(Vec::new(), then)),
                    Box::new(Tree::Answer(Vec::new(), other)),
                );
                tree.value(self.graph).map_err(|(one, two)| {
                    self.problem(
                        expr.line,
                        format!(
                            "this is `{}` on one side and `{}` on the other",
                            one.name(),
                            two.name()
                        ),
                    )
                })?
            }
            Kind::Pick { most, items } => {
                let mut picked = None;
                for item in items {
                    let value = self.number(item)?;
                    picked = Some(match picked {
                        None => value,
                        Some(best) => {
                            let cmp = if *most { Cmp::Ge } else { Cmp::Le };
                            let keep = self.graph.compare(cmp, best, value);
                            self.graph.choose(keep, best, value)
                        }
                    });
                }
                Val::Num(picked.ok_or_else(|| self.problem(expr.line, "this has no value"))?)
            }
            // Every number that is read is whole and within the limit.
            Kind::IsWhole { value, .. } => {
                self.number(value)?;
                Val::Bool(self.graph.truth(true))
            }
            Kind::Call(name, args) => self.call(name, args, expr.line)?,
        })
    }

    fn call(&mut self, name: &str, args: &[Expr], line: usize) -> Read<Val> {
        if self.locals.iter().any(|(known, _)| known == name) {
            return Err(self.problem(line, format!("`{name}` is a value here, not a function")));
        }
        let (file, function) = match self.code.find(self.file, name, line)? {
            Found::Function(file, function) => (file, function),
            Found::Const(..) => {
                return Err(self.problem(line, format!("`{name}` is a value, not a function")));
            }
        };
        if self.calls.contains(&(file, function.name.clone())) {
            return Err(self.problem(
                line,
                format!("`{name}` calls itself, which is not read; write it as a formula"),
            ));
        }
        if self.calls.len() == MAX_CALLS {
            return Err(self.problem(line, "functions call each other too deeply here"));
        }
        if args.len() != function.params.len() {
            return Err(self.problem(
                line,
                format!(
                    "`{name}` takes {} inputs and is given {}",
                    function.params.len(),
                    args.len()
                ),
            ));
        }
        let mut inputs = Vec::with_capacity(args.len());
        for (arg, (input, ty)) in args.iter().zip(&function.params) {
            let value = self.expr(arg)?;
            self.fits(Some(*ty), value, arg.line, input)?;
            inputs.push(value);
        }
        self.value(file, &function, inputs)
    }

    /// A `const` outside the functions.
    fn constant(&mut self, name: &str, line: usize) -> Read<Val> {
        let (file, value) = match self.code.find(self.file, name, line)? {
            Found::Const(file, value) => (file, value),
            Found::Function(..) => {
                return Err(self.problem(line, format!("`{name}` is a function; call it")));
            }
        };
        let call = (file, format!("const {name}"));
        if self.calls.contains(&call) {
            return Err(self.problem(line, format!("`{name}` is made from itself")));
        }
        let outer = (
            std::mem::take(&mut self.locals),
            std::mem::replace(&mut self.file, file),
        );
        self.calls.push(call);
        let value = self.expr(&value);
        self.calls.pop();
        (self.locals, self.file) = outer;
        value
    }
}

fn step_condition(step: &Step) -> &Expr {
    match step {
        Step::If { condition, .. } => condition,
        Step::Const { value, .. } | Step::Return(value) | Step::Call(value) => value,
        Step::Throw => unreachable!("only an `if` has branches"),
    }
}
