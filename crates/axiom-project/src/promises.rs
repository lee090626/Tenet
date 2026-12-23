//! `promises.ax`: conditions between the answers of a project's rules.
//!
//! A promise covers every input that all the rules it names accept. That
//! range is read from the rules and never from the promise, so a rule that
//! starts to accept more inputs is held to the promise for those too.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axiom_parser::{BinaryOp, Contract, DeclarationKind, Span, SpecExpr, Type};

use super::{
    ContractId, ImportCache, ModuleInfo, Project, Size, canonical, inlined_size, link_project,
    parse_at, resolve_import, result_body, substitute, visit_module, within,
};

/// The promises file, beside the project file.
pub const PROMISES: &str = "promises.ax";

/// A rule a promise names, with the inputs it passes.
#[derive(Debug, Clone, PartialEq)]
pub struct PromiseCall {
    /// The rule, as the promise writes it.
    pub rule: String,
    pub callee: Contract,
    /// Each input and the answer, over the promise's own inputs.
    pub args: Vec<SpecExpr>,
    pub answer: SpecExpr,
}

#[derive(Debug, Clone)]
pub struct LinkedPromise {
    pub name: String,
    pub line: usize,
    /// Answers 1 where the promise holds and 0 elsewhere, for the inputs that
    /// meet the promise's `need` lines and every rule it names.
    pub contract: Contract,
    /// Answers 1 where every `-` the promise itself writes stays at 0 or
    /// above, for the same inputs; elsewhere the promise means nothing.
    /// `None` when it writes none.
    pub defined: Option<Contract>,
    pub calls: Vec<PromiseCall>,
}

impl Project {
    /// The `.ax` files in the project folder whose rules this project does not
    /// check. A file that only gives types to the others has none. Folders that
    /// are another project, build output or hidden are left out, and so are
    /// links.
    pub fn unread_files(&self) -> Result<Vec<PathBuf>, String> {
        let root = canonical(&self.config.root)?;
        let promises = root.join(PROMISES);
        let mut unread = Vec::new();
        let mut folders = vec![root.clone()];
        while let Some(folder) = folders.pop() {
            let read = |error| format!("cannot read {}: {error}", folder.display());
            for entry in fs::read_dir(&folder).map_err(read)? {
                let entry = entry.map_err(read)?;
                let kind = entry.file_type().map_err(read)?;
                let path = entry.path();
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if kind.is_dir() {
                    let skipped = name.starts_with('.')
                        || matches!(&*name, "dist" | "target" | "node_modules");
                    if !skipped && super::config_in(&path).is_none() {
                        folders.push(path);
                    }
                } else if kind.is_file()
                    && path
                        .extension()
                        .is_some_and(|extension| extension.eq_ignore_ascii_case("ax"))
                    && path != promises
                    && !self.files.contains(&path)
                {
                    unread.push(path);
                }
            }
        }
        if !unread.is_empty() {
            let named = self.named_files(&root);
            unread.retain(|path| !(named.contains(path) && holds_no_rule(path, &root)));
        }
        unread.sort();
        Ok(unread)
    }

    /// Every file the `from` lines of this project reach. One named only for
    /// its types is not in `files`: its types are written out where it is used.
    fn named_files(&self, root: &Path) -> HashSet<PathBuf> {
        let mut named = HashSet::new();
        let mut left = self.files.clone();
        left.push(root.join(PROMISES));
        while let Some(path) = left.pop() {
            if !named.insert(path.clone()) {
                continue;
            }
            // Read only files the load could read too.
            if within(root, &path).is_err() {
                continue;
            }
            let Ok(source) = fs::read_to_string(&path) else {
                continue;
            };
            left.extend(
                axiom_parser::from_files(&source)
                    .iter()
                    .filter_map(|file| canonical(&super::from_path(&path, file).ok()?).ok()),
            );
        }
        named
    }

    /// Where the project's promises file is, or would be.
    pub fn promises_path(&self) -> PathBuf {
        self.config.root.join(PROMISES)
    }

    /// The text of the project's promises file, if it has one. A rule file
    /// that has this name and no promises is not one.
    pub fn promises_source(&self) -> Result<Option<String>, String> {
        let path = self.promises_path();
        // A link that leads nowhere is an error below, not a missing file.
        if path.symlink_metadata().is_err() {
            return Ok(None);
        }
        let real = canonical(&path)?;
        within(&canonical(&self.config.root)?, &real)?;
        let source = fs::read_to_string(&real)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        if self.files.contains(&real) && !axiom_parser::has_promises(&source) {
            return Ok(None);
        }
        Ok(Some(source))
    }

    /// Links the promises in `source` to this project's rules, as if `source`
    /// were the project's promises file. Errors name the file as `shown`.
    pub fn link_promises(&self, source: &str, shown: &Path) -> Result<Vec<LinkedPromise>, String> {
        let root = canonical(&self.config.root)?;
        let path = root.join(PROMISES);
        self.link_promises_at(source, &root, &path)
            .map_err(|error| {
                error.replace(&path.display().to_string(), &shown.display().to_string())
            })
    }

    fn link_promises_at(
        &self,
        source: &str,
        root: &Path,
        path: &Path,
    ) -> Result<Vec<LinkedPromise>, String> {
        let at = |line: usize, message: String| format!("{}:{line}: {message}", path.display());
        if self.files.iter().any(|file| file == path) {
            return Err(format!(
                "{}: this project uses {PROMISES} as a rule file; rename it to keep promises there",
                path.display()
            ));
        }
        let file = axiom_parser::promise_file(source)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let mut cache = ImportCache::default();
        let mut modules = Vec::new();
        visit_module(
            &self.config.entry,
            &mut modules,
            &mut Vec::new(),
            &mut cache,
            root,
        )?;
        // The rules proven and the rules the promises are about must be one.
        let same = modules.len() == self.files.len()
            && modules.iter().all(|module| {
                self.source_contents.get(&module.path) == Some(&module.source_contents)
            });
        if !same {
            return Err("a rule file changed while it was being checked; run it again".to_string());
        }
        // Show the user's own line, not the rule it was read as.
        let prefix = format!("{}: ", path.display());
        let own_line = |error: String| match error.strip_prefix(&prefix) {
            Some(error) => format!(
                "{prefix}{}",
                axiom_parser::promise_error(error.to_string(), source)
            ),
            None => error,
        };
        let module = parse_at(path, &file.rules, &mut cache, root).map_err(own_line)?;
        for import in &module.imports {
            let target = resolve_import(path, import)?;
            if !modules.iter().any(|module| module.path == target) {
                return Err(at(
                    import.span.line,
                    format!(
                        "{} is not used by {}, so its rules are not built",
                        import.path,
                        self.config.entry.display()
                    ),
                ));
            }
        }
        modules.push(ModuleInfo {
            path: path.to_path_buf(),
            module,
            source_contents: Arc::from(file.rules.as_bytes()),
            fingerprint: 0,
        });
        let linked = link_project(self.config.clone(), modules).map_err(own_line)?;

        let mut promises = Vec::new();
        for own in linked.contracts.iter().filter(|own| own.source == path) {
            let name = &own.contract.name;
            // A promise about each item of a list is one contract per item.
            let written = file
                .promises
                .iter()
                .filter(|promise| {
                    name.strip_prefix(&promise.name)
                        .is_some_and(|rest| rest.is_empty() || rest.starts_with('_'))
                })
                .max_by_key(|promise| promise.name.len())
                .ok_or_else(|| format!("{}: no promise is named {name}", path.display()))?;
            let promise = Linking {
                project: &linked,
                path,
                needs: Vec::new(),
                calls: Vec::new(),
                vouching: Vec::new(),
                signed: signed(&own.contract),
                differences: Vec::new(),
            }
            .promise(own.contract.clone(), written.line)
            .map_err(|error| at(written.line, format!("promise {name}: {error}")))?;
            promises.push(promise);
        }
        // Each promise written must be checked: a missing one must not pass.
        if let Some(lost) = file.promises.iter().find(|written| {
            !promises
                .iter()
                .any(|promise: &LinkedPromise| promise.line == written.line)
        }) {
            return Err(at(
                lost.line,
                format!("promise {} cannot be checked", lost.name),
            ));
        }
        Ok(promises)
    }
}

/// Whether the file at `path` reads as one with no rule and no page.
fn holds_no_rule(path: &Path, root: &Path) -> bool {
    fs::read_to_string(path).is_ok_and(|source| {
        parse_at(path, &source, &mut ImportCache::default(), root)
            .is_ok_and(|module| module.contracts.is_empty() && module.pages.is_empty())
    })
}

/// Whether the contract's numbers can be negative.
fn signed(contract: &Contract) -> bool {
    contract.return_type == Type::I32 || contract.params.iter().any(|param| param.ty == Type::I32)
}

struct Linking<'a> {
    project: &'a Project,
    path: &'a Path,
    /// What the rules named so far need of the promise's inputs.
    needs: Vec<SpecExpr>,
    calls: Vec<PromiseCall>,
    /// The needs above that rest on no `-` the promise writes in an input.
    vouching: Vec<SpecExpr>,
    signed: bool,
    /// `a >= b` for each `a - b` the promise writes.
    differences: Vec<SpecExpr>,
}

impl Linking<'_> {
    fn promise(mut self, mut contract: Contract, line: usize) -> Result<LinkedPromise, String> {
        if contract.list.is_some()
            || contract.repeat.is_some()
            || !contract
                .params
                .iter()
                .all(|param| matches!(param.ty, Type::U32 | Type::I32 | Type::Bool))
        {
            return Err("promises over lists of any length are not supported yet".to_string());
        }
        let id = ContractId {
            source: self.path.to_path_buf(),
            name: contract.name.clone(),
        };
        // As written, with the rule calls still in it.
        let written = &self
            .project
            .verification_summary(&id)
            .ok_or("it is not linked")?
            .contract;
        // A `need` line with a `-` of its own cannot vouch for that `-`: one
        // that goes below 0 would leave its inputs out of the promise.
        for need in &written.requires {
            let before = self.differences.len();
            let inlined = self.inline(need)?;
            if self.differences.len() == before {
                self.vouching.push(inlined);
            }
        }
        for clause in &written.ensures {
            self.inline(clause)?;
        }
        if self.calls.is_empty() {
            return Err("it names no rule from another file".to_string());
        }
        if let Some(unused) = contract.params.iter().find(|param| {
            !self
                .calls
                .iter()
                .flat_map(|call| &call.args)
                .any(|arg| super::mentions_name(arg, &param.name))
        }) {
            return Err(format!(
                "its input `{}` is not passed to any rule; remove it",
                unused.name
            ));
        }
        for need in self.needs {
            if !contract.requires.contains(&need) {
                contract.requires.push(need);
                contract.requires_spans.push(Span { line: 0, column: 0 });
            }
        }
        let defined = self
            .differences
            .into_iter()
            .reduce(|all, next| SpecExpr::Binary(BinaryOp::And, Box::new(all), Box::new(next)));
        let defined = defined.map(|all| {
            let answer = SpecExpr::If(
                Box::new(all),
                Box::new(SpecExpr::Number(1)),
                Box::new(SpecExpr::Number(0)),
            );
            let result = SpecExpr::Ident("result".to_string());
            let mut defined = contract.clone();
            defined.requires = self.vouching;
            defined.requires_spans = vec![Span { line: 0, column: 0 }; defined.requires.len()];
            defined.ensures = vec![SpecExpr::Binary(
                BinaryOp::Eq,
                Box::new(result),
                Box::new(answer),
            )];
            defined
        });
        Ok(LinkedPromise {
            name: contract.name.clone(),
            line,
            contract,
            defined,
            calls: self.calls,
        })
    }

    /// `expr` with every rule call replaced by the rule's answer. Keeps each
    /// call, and what the rule needs of the inputs it is given.
    fn inline(&mut self, expr: &SpecExpr) -> Result<SpecExpr, String> {
        let SpecExpr::Call(name, args) = expr else {
            let expr = expr.try_map_children(|child| self.inline(child))?;
            if let SpecExpr::Binary(BinaryOp::SubChecked, left, right) = &expr {
                self.differences
                    .push(SpecExpr::Binary(BinaryOp::Ge, left.clone(), right.clone()));
            }
            return Ok(expr);
        };
        let mut subtracts = Vec::with_capacity(args.len());
        let args = args
            .iter()
            .map(|arg| {
                let before = self.differences.len();
                let arg = self.inline(arg)?;
                subtracts.push(self.differences.len() > before);
                let size = Size::of(&arg);
                Ok((arg, size))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let id = self
            .project
            .verification_callee_ids
            .get(self.path)
            .and_then(|names| names.get(name))
            .ok_or_else(|| format!("unknown rule {name}"))?;
        if id.source == self.path {
            return Err(format!(
                "it uses `{name}`, which is a promise and has no answer"
            ));
        }
        let callee = &self
            .project
            .contracts
            .iter()
            .find(|linked| ContractId::from(*linked) == *id)
            .ok_or_else(|| format!("unknown rule {name}"))?
            .contract;
        if callee.kind != DeclarationKind::Contract
            || callee.list.is_some()
            || callee.repeat.is_some()
        {
            return Err(format!(
                "promises about {name} are not supported yet: it repeats, or takes a list of any length"
            ));
        }
        // The rule's own comparisons would be read with the promise's sign.
        if signed(callee) != self.signed {
            return Err(if self.signed {
                format!("{name} cannot be negative, so the promise must not say `can be negative`")
            } else {
                format!(
                    "{name} can be negative; write `can be negative` after the promise's inputs"
                )
            });
        }
        let params: Vec<String> = callee.params.iter().map(|p| p.name.clone()).collect();
        let answer = result_body(callee)?;
        for body in callee.requires.iter().chain([answer]) {
            inlined_size(body, &params, &args).check(name)?;
        }
        let args: Vec<SpecExpr> = args.into_iter().map(|(arg, _)| arg).collect();
        let values = params.iter().cloned().zip(args.iter().cloned()).collect();
        for need in &callee.requires {
            // A need of an input with a `-` cannot vouch for that `-` either.
            let vouches = !params
                .iter()
                .zip(&subtracts)
                .any(|(param, subtracts)| *subtracts && super::mentions_name(need, param));
            let need = substitute(need, &values);
            if vouches && !self.vouching.contains(&need) {
                self.vouching.push(need.clone());
            }
            if !self.needs.contains(&need) {
                self.needs.push(need);
            }
        }
        let answer = substitute(answer, &values);
        let call = PromiseCall {
            rule: name.clone(),
            callee: callee.clone(),
            args,
            answer: answer.clone(),
        };
        if !self.calls.contains(&call) {
            self.calls.push(call);
        }
        Ok(answer)
    }
}
