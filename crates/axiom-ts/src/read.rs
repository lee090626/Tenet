//! Reads a TypeScript file. What lies outside the part Tenet reads becomes a
//! [`Problem`] of the function it stands in, and matters only if that function
//! is called.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, ArrowFunctionBody, BindingPattern, Declaration, Expression, FormalParameters,
    FunctionBody, ImportDeclarationSpecifier, ModuleExportName, SimpleAssignmentTarget, Statement,
    TSType, TSTypeAnnotation, VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType, Span};
use oxc_syntax::operator::{BinaryOperator, LogicalOperator, UnaryOperator};

use crate::LIMIT;
use crate::code::{Arith, Expr, File, Function, Item, Kind, Order, Problem, Step, Ty};

/// The deepest an expression or a block may nest. Reading, proving and running
/// code all follow its nesting.
const MAX_NESTING: usize = 100;

pub(crate) fn file(path: &Path, source: &str) -> Result<File, Problem> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    let reader = Reader {
        path,
        lines: source
            .bytes()
            .enumerate()
            .filter(|(_, byte)| *byte == b'\n')
            .map(|(at, _)| at)
            .collect(),
        nesting: Cell::new(0),
    };
    if let Some(error) = parsed.diagnostics.first() {
        let at = (error.labels.first()).map_or(0, |label| label.offset() as u32);
        return Err(reader.problem(
            Span::new(at, at),
            format!("this is not valid TypeScript: {}", error.message),
        ));
    }
    let mut changed = Changed::default();
    changed.visit_program(&parsed.program);
    let mut file = File {
        path: path.to_path_buf(),
        items: HashMap::new(),
        exports: Vec::new(),
        exports_all: Vec::new(),
    };
    for statement in &parsed.program.body {
        reader.statement(statement, &mut file);
    }
    for (name, item) in &mut file.items {
        if let Some(span) = changed.names.get(name.as_str())
            && matches!(item, Item::Function(_) | Item::Const(_))
        {
            let message = format!("`{name}` is changed here; give the new value its own name");
            *item = Item::Unread(reader.problem(*span, message));
        }
    }
    for known in ["Math", "Number"] {
        // Whatever the file says these are, they are not what this crate takes them for.
        let own = file.items.contains_key(known);
        if let Some(span) = changed
            .names
            .get(known)
            .copied()
            .or(own.then(|| Span::new(0, 0)))
        {
            let message = format!("this file gives `{known}` another meaning");
            let problem = reader.problem(span, message);
            for item in file.items.values_mut() {
                if matches!(item, Item::Function(_) | Item::Const(_)) {
                    *item = Item::Unread(problem.clone());
                }
            }
        }
    }
    Ok(file)
}

/// The names a file assigns to, or whose members it assigns to.
#[derive(Default)]
struct Changed {
    names: HashMap<String, Span>,
}

impl<'a> Visit<'a> for Changed {
    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        let name = match target {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(name) => Some(name),
            SimpleAssignmentTarget::StaticMemberExpression(member) => match &member.object {
                Expression::Identifier(name) => Some(name),
                _ => None,
            },
            SimpleAssignmentTarget::ComputedMemberExpression(member) => match &member.object {
                Expression::Identifier(name) => Some(name),
                _ => None,
            },
            _ => None,
        };
        if let Some(name) = name {
            self.names.insert(name.name.to_string(), target.span());
        }
        walk::walk_simple_assignment_target(self, target);
    }

    fn visit_assignment_target_property_identifier(
        &mut self,
        target: &oxc_ast::ast::AssignmentTargetPropertyIdentifier<'a>,
    ) {
        let name = target.binding.name.to_string();
        self.names.insert(name, target.span);
        walk::walk_assignment_target_property_identifier(self, target);
    }
}

struct Reader<'a> {
    path: &'a Path,
    /// Where each line ends.
    lines: Vec<usize>,
    nesting: Cell<usize>,
}

type Read<T> = Result<T, Problem>;

impl Reader<'_> {
    fn line(&self, span: Span) -> usize {
        self.lines.partition_point(|end| *end < span.start as usize) + 1
    }

    fn problem(&self, span: Span, message: impl Into<String>) -> Problem {
        Problem {
            file: self.path.to_path_buf(),
            line: self.line(span),
            message: message.into(),
        }
    }

    fn add(&self, file: &mut File, name: &str, span: Span, item: Item) {
        let twice = file.items.contains_key(name);
        let item = if twice {
            Item::Unread(self.problem(span, format!("`{name}` is declared more than once")))
        } else {
            item
        };
        file.items.insert(name.to_string(), item);
    }

    fn statement(&self, statement: &Statement<'_>, file: &mut File) {
        match statement {
            Statement::ImportDeclaration(import) => {
                for specifier in import.specifiers.iter().flatten() {
                    let (local, imported) = match specifier {
                        ImportDeclarationSpecifier::ImportSpecifier(one) => {
                            (&one.local, Some(export_name(&one.imported)))
                        }
                        ImportDeclarationSpecifier::ImportDefaultSpecifier(one) => {
                            (&one.local, Some("default".to_string()))
                        }
                        ImportDeclarationSpecifier::ImportNamespaceSpecifier(one) => {
                            (&one.local, None)
                        }
                    };
                    let item = match imported {
                        Some(name) => self.import(
                            &import.source.value.display().to_string(),
                            name,
                            import.span,
                        ),
                        None => Item::Unread(self.problem(
                            import.span,
                            "`import * as` is not read; import each function by name",
                        )),
                    };
                    self.add(file, &local.name, local.span, item);
                }
            }
            Statement::ExportDeclaration(export) => {
                for name in self.declaration(&export.declaration, file) {
                    file.exports.push((name.clone(), name));
                }
            }
            Statement::ExportNamedDeclaration(export) => {
                for one in &export.specifiers {
                    let pair = (export_name(&one.exported), export_name(&one.local));
                    file.exports.push(pair);
                }
            }
            Statement::ExportFromDeclaration(export) => {
                for one in &export.specifiers {
                    let name = export_name(&one.exported);
                    let item = self.import(
                        &export.source.value.display().to_string(),
                        export_name(&one.local),
                        one.span,
                    );
                    // No name in the file has a space, so nothing in it can mean this one.
                    let local = format!("{name} from");
                    self.add(file, &local, one.span, item);
                    file.exports.push((name, local));
                }
            }
            Statement::ExportAllDeclaration(export) => {
                file.exports_all.push(self.problem(
                    export.span,
                    "`export *` is not read; export each name on its own",
                ));
            }
            Statement::ExportDefaultDeclaration(export) => {
                let problem = self.problem(
                    export.span,
                    "`export default` is not read; export the function by name",
                );
                self.add(file, "default", export.span, Item::Unread(problem));
                file.exports.push(("default".into(), "default".into()));
            }
            other => {
                if let Some(declaration) = other.as_declaration() {
                    self.declaration(declaration, file);
                }
            }
        }
    }

    fn import(&self, from: &str, name: String, span: Span) -> Item {
        if from.starts_with("./") || from.starts_with("../") {
            let folder = self.path.parent().unwrap_or(Path::new(""));
            return Item::Import(joined(folder, from), name);
        }
        Item::Unread(self.problem(
            span,
            format!("`{name}` comes from the package `{from}`; only functions in files named by a relative path (`./pay.ts`) are read"),
        ))
    }

    /// Adds what is declared, and answers its names.
    fn declaration(&self, declaration: &Declaration<'_>, file: &mut File) -> Vec<String> {
        match declaration {
            Declaration::FunctionDeclaration(function) => {
                let Some(id) = &function.id else {
                    return Vec::new();
                };
                let name = id.name.to_string();
                let read = self.function(&name, function);
                let item = read.map_or_else(Item::Unread, |one| Item::Function(Rc::new(one)));
                self.add(file, &name, function.span, item);
                vec![name]
            }
            Declaration::VariableDeclaration(variables) => {
                let mut names = Vec::new();
                for (name, span, read) in self.variables(variables) {
                    self.add(file, &name, span, read.unwrap_or_else(Item::Unread));
                    names.push(name);
                }
                names
            }
            Declaration::ClassDeclaration(class) => {
                let Some(id) = &class.id else {
                    return Vec::new();
                };
                let problem = self.problem(class.span, "classes are not read; write a function");
                self.add(file, &id.name, class.span, Item::Unread(problem));
                vec![id.name.to_string()]
            }
            Declaration::TSEnumDeclaration(one) => {
                let problem = self.problem(one.span, "an `enum` is not read; use `const` numbers");
                self.add(file, &one.id.name, one.span, Item::Unread(problem));
                vec![one.id.name.to_string()]
            }
            _ => Vec::new(),
        }
    }

    fn variables(&self, all: &VariableDeclaration<'_>) -> Vec<(String, Span, Read<Item>)> {
        let mut found = Vec::new();
        for one in &all.declarations {
            let BindingPattern::BindingIdentifier(id) = &one.id else {
                let mut names = Names::default();
                names.visit_binding_pattern(&one.id);
                for name in names.0 {
                    let problem = self.problem(
                        one.span,
                        "taking values apart (`{ a }`, `[a]`) is not read; name each value with its own `const`",
                    );
                    found.push((name, one.span, Err(problem)));
                }
                continue;
            };
            let name = id.name.to_string();
            let read = if all.kind != VariableDeclarationKind::Const {
                Err(self.problem(
                    one.span,
                    format!(
                        "`{name}` is a variable outside the function; make it a `const` or an input"
                    ),
                ))
            } else {
                match &one.init {
                    Some(Expression::ArrowFunctionExpression(arrow)) => self
                        .arrow(&name, arrow)
                        .map(|one| Item::Function(Rc::new(one))),
                    Some(Expression::FunctionExpression(function)) => self
                        .function(&name, function)
                        .map(|one| Item::Function(Rc::new(one))),
                    Some(value) => self.expr(value).map(Item::Const),
                    None => Err(self.problem(one.span, format!("`{name}` has no value"))),
                }
            };
            found.push((name, one.span, read));
        }
        found
    }

    fn function(&self, name: &str, function: &oxc_ast::ast::Function<'_>) -> Read<Function> {
        if function.r#async || function.generator {
            return Err(self.problem(
                function.span,
                format!("`{name}` is `async` or a generator; write a plain function"),
            ));
        }
        if let Some(generic) = &function.type_parameters {
            return Err(self.generic(name, generic.span));
        }
        let Some(body) = &function.body else {
            return Err(self.problem(function.span, format!("`{name}` has no body")));
        };
        Ok(Function {
            name: name.to_string(),
            line: self.line(function.span),
            params: self.params(&function.params)?,
            answer: self.answer(function.return_type.as_deref())?,
            steps: self.body(body)?,
        })
    }

    fn arrow(
        &self,
        name: &str,
        arrow: &oxc_ast::ast::ArrowFunctionExpression<'_>,
    ) -> Read<Function> {
        if arrow.r#async {
            return Err(self.problem(
                arrow.span,
                format!("`{name}` is `async`; write a plain function"),
            ));
        }
        if let Some(generic) = &arrow.type_parameters {
            return Err(self.generic(name, generic.span));
        }
        let steps = match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => self.body(body)?,
            body => {
                let value = body
                    .as_expression()
                    .ok_or_else(|| self.problem(arrow.span, "this function body is not read"))?;
                vec![Step::Return(self.expr(value)?)]
            }
        };
        Ok(Function {
            name: name.to_string(),
            line: self.line(arrow.span),
            params: self.params(&arrow.params)?,
            answer: self.answer(arrow.return_type.as_deref())?,
            steps,
        })
    }

    fn generic(&self, name: &str, span: Span) -> Problem {
        self.problem(
            span,
            format!("`{name}` is generic; write the types out as `number` or `boolean`"),
        )
    }

    fn params(&self, params: &FormalParameters<'_>) -> Read<Vec<(String, Ty)>> {
        if let Some(rest) = &params.rest {
            return Err(self.problem(rest.span, "`...` inputs are not read; name each input"));
        }
        let mut read: Vec<(String, Ty)> = Vec::new();
        for param in &params.items {
            let BindingPattern::BindingIdentifier(id) = &param.pattern else {
                return Err(self.problem(
                    param.span,
                    "an object or array as an input is not read; make each value its own input",
                ));
            };
            if param.optional || param.initializer.is_some() {
                return Err(self.problem(
                    param.span,
                    format!("`{}` may be left out; make callers give it", id.name),
                ));
            }
            let Some(annotation) = &param.type_annotation else {
                return Err(self.problem(
                    param.span,
                    format!("`{}` has no type; write `{}: number`", id.name, id.name),
                ));
            };
            let ty = self.ty(annotation)?;
            if ty == Ty::Nothing {
                return Err(self.problem(param.span, "an input cannot be `void`"));
            }
            if read.iter().any(|(name, _)| *name == id.name.as_str()) {
                return Err(self.problem(param.span, format!("`{}` is an input twice", id.name)));
            }
            read.push((self.name(&id.name, id.span)?, ty));
        }
        Ok(read)
    }

    fn answer(&self, annotation: Option<&TSTypeAnnotation<'_>>) -> Read<Option<Ty>> {
        annotation.map(|annotation| self.ty(annotation)).transpose()
    }

    fn ty(&self, annotation: &TSTypeAnnotation<'_>) -> Read<Ty> {
        match &annotation.type_annotation {
            TSType::TSNumberKeyword(_) => Ok(Ty::Number),
            TSType::TSBooleanKeyword(_) => Ok(Ty::Boolean),
            TSType::TSVoidKeyword(_) => Ok(Ty::Nothing),
            other => Err(self.problem(
                other.span(),
                "only the types `number` and `boolean` are read; split other values into numbers",
            )),
        }
    }

    /// A name the code gives a value, which may not hide what this crate reads by name.
    fn name(&self, name: &str, span: Span) -> Read<String> {
        if matches!(name, "Math" | "Number") {
            return Err(self.problem(span, format!("`{name}` is given another meaning here")));
        }
        Ok(name.to_string())
    }

    fn body(&self, body: &FunctionBody<'_>) -> Read<Vec<Step>> {
        let steps = self.steps(&body.statements)?;
        // Refusing an input comes first, so what a function accepts can be read at its top.
        let mut started = false;
        for (step, statement) in steps.iter().zip(
            body.statements
                .iter()
                .filter(|one| !matches!(one, Statement::EmptyStatement(_))),
        ) {
            let refuses = only_refuses(step);
            if started && throws(step) {
                return Err(self.problem(
                    statement.span(),
                    "a `throw` after other steps is not read; move the check to the top of the function",
                ));
            }
            if !refuses {
                if throws(step) {
                    return Err(self.problem(
                        statement.span(),
                        "a `throw` mixed with answers is not read; write it as `if (...) throw ...;` at the top of the function",
                    ));
                }
                started = true;
            }
        }
        Ok(steps)
    }

    fn steps(&self, statements: &[Statement<'_>]) -> Read<Vec<Step>> {
        let mut steps = Vec::new();
        for statement in statements {
            self.step(statement, &mut steps)?;
        }
        Ok(steps)
    }

    fn deeper<T>(&self, span: Span, read: impl FnOnce(&Self) -> Read<T>) -> Read<T> {
        let outside = self.nesting.get();
        if outside == MAX_NESTING {
            return Err(self.problem(span, "this is nested too deeply; split it with `const`"));
        }
        self.nesting.set(outside + 1);
        let read = read(self);
        self.nesting.set(outside);
        read
    }

    fn step(&self, statement: &Statement<'_>, steps: &mut Vec<Step>) -> Read<()> {
        let span = statement.span();
        let refuse = |what: &str| Err(self.problem(span, what));
        match statement {
            Statement::EmptyStatement(_) => {}
            Statement::ReturnStatement(answer) => match &answer.argument {
                Some(value) => steps.push(Step::Return(self.expr(value)?)),
                None => return refuse("a `return` without a value is not read"),
            },
            Statement::ThrowStatement(_) => steps.push(Step::Throw),
            Statement::IfStatement(one) => {
                let step = self.deeper(span, |reader| {
                    Ok(Step::If {
                        line: reader.line(span),
                        condition: reader.expr(&one.test)?,
                        then: reader.block(&one.consequent)?,
                        other: match &one.alternate {
                            Some(other) => reader.block(other)?,
                            None => Vec::new(),
                        },
                    })
                })?;
                steps.push(step);
            }
            Statement::VariableDeclaration(all) => {
                if matches!(
                    all.kind,
                    VariableDeclarationKind::Using | VariableDeclarationKind::AwaitUsing
                ) {
                    return refuse("`using` is not read; use `const`");
                }
                if all.kind == VariableDeclarationKind::Var {
                    return refuse("`var` is not read; use `const`");
                }
                for one in &all.declarations {
                    let BindingPattern::BindingIdentifier(id) = &one.id else {
                        return refuse(
                            "taking values apart (`{ a }`, `[a]`) is not read; name each value with its own `const`",
                        );
                    };
                    let Some(value) = &one.init else {
                        return refuse(
                            "a variable that gets its value later is not read; use `const` with `a ? b : c`, or a function that returns it",
                        );
                    };
                    steps.push(Step::Const {
                        name: self.name(&id.name, id.span)?,
                        ty: self.answer(one.type_annotation.as_deref())?,
                        value: self.expr(value)?,
                    });
                }
            }
            Statement::ExpressionStatement(one) => match plain(&one.expression) {
                Expression::AssignmentExpression(_) | Expression::UpdateExpression(_) => {
                    return refuse(
                        "changing a variable is not read; give the new value its own `const`",
                    );
                }
                Expression::CallExpression(_) => {
                    let call = self.expr(&one.expression)?;
                    if !matches!(call.kind, Kind::Call(..)) {
                        return refuse("this line has no effect");
                    }
                    steps.push(Step::Call(call));
                }
                other => {
                    self.expr(other)?;
                    return refuse("this line has no effect");
                }
            },
            Statement::ForStatement(_)
            | Statement::ForInStatement(_)
            | Statement::ForOfStatement(_)
            | Statement::WhileStatement(_)
            | Statement::DoWhileStatement(_) => {
                return refuse("loops are not read; write the total as a formula");
            }
            Statement::SwitchStatement(_) => {
                return refuse("`switch` is not read; write `if (...) return ...;` for each case");
            }
            Statement::TryStatement(_) => return refuse("`try` is not read"),
            Statement::BlockStatement(_) => {
                return refuse("a `{ }` block on its own is not read");
            }
            Statement::FunctionDeclaration(_) | Statement::ClassDeclaration(_) => {
                return refuse(
                    "a function inside a function is not read; move it to the top of the file",
                );
            }
            _ => return refuse("this statement is not read"),
        }
        Ok(())
    }

    fn block(&self, statement: &Statement<'_>) -> Read<Vec<Step>> {
        match statement {
            Statement::BlockStatement(block) => self.steps(&block.body),
            one => {
                let mut steps = Vec::new();
                self.step(one, &mut steps)?;
                Ok(steps)
            }
        }
    }

    fn boxed(&self, value: &Expression<'_>) -> Read<Box<Expr>> {
        self.expr(value).map(Box::new)
    }

    fn expr(&self, value: &Expression<'_>) -> Read<Expr> {
        let value = plain(value);
        let span = value.span();
        let kind = self.deeper(span, |reader| reader.kind(value))?;
        Ok(Expr {
            line: self.line(span),
            kind,
        })
    }

    fn kind(&self, value: &Expression<'_>) -> Read<Kind> {
        let span = value.span();
        let refuse = |what: &str| Err(self.problem(span, what));
        Ok(match value {
            Expression::NumericLiteral(number) => Kind::Number(self.number(number.value, span)?),
            Expression::BooleanLiteral(one) => Kind::Boolean(one.value),
            Expression::Identifier(name) => Kind::Name(name.name.to_string()),
            Expression::UnaryExpression(one) => match one.operator {
                UnaryOperator::UnaryNegation => match plain(&one.argument) {
                    Expression::NumericLiteral(number) => {
                        Kind::Number(-self.number(number.value, span)?)
                    }
                    _ => Kind::Negative(self.boxed(&one.argument)?),
                },
                UnaryOperator::LogicalNot => Kind::Not(self.boxed(&one.argument)?),
                UnaryOperator::BitwiseNot => return refuse(BITS),
                UnaryOperator::UnaryPlus => {
                    return refuse("`+` before a value is not read; leave it out");
                }
                _ => return refuse("this operator is not read"),
            },
            Expression::BinaryExpression(one) => {
                let order = |order| Some(order);
                let compare = match one.operator {
                    BinaryOperator::StrictEquality => order(Order::Eq),
                    BinaryOperator::StrictInequality => order(Order::Ne),
                    BinaryOperator::LessThan => order(Order::Lt),
                    BinaryOperator::LessEqualThan => order(Order::Le),
                    BinaryOperator::GreaterThan => order(Order::Gt),
                    BinaryOperator::GreaterEqualThan => order(Order::Ge),
                    _ => None,
                };
                let arith = match one.operator {
                    BinaryOperator::Addition => Some(Arith::Add),
                    BinaryOperator::Subtraction => Some(Arith::Sub),
                    BinaryOperator::Multiplication => Some(Arith::Mul),
                    BinaryOperator::Remainder => Some(Arith::Rem),
                    _ => None,
                };
                if let Some(order) = compare {
                    Kind::Compare(order, self.boxed(&one.left)?, self.boxed(&one.right)?)
                } else if let Some(op) = arith {
                    Kind::Arith(op, self.boxed(&one.left)?, self.boxed(&one.right)?)
                } else {
                    return refuse(match one.operator {
                        BinaryOperator::Equality => "`==` is not read; write `===`",
                        BinaryOperator::Inequality => "`!=` is not read; write `!==`",
                        BinaryOperator::Division => {
                            "`/` can give a fraction; write `Math.floor(a / b)` or `Math.ceil(a / b)`"
                        }
                        BinaryOperator::Exponential => {
                            "`**` is not read; write the multiplication out"
                        }
                        BinaryOperator::In | BinaryOperator::Instanceof => {
                            "this operator is not read"
                        }
                        _ => BITS,
                    });
                }
            }
            Expression::LogicalExpression(one) => {
                let sides = |reader: &Self| {
                    Ok::<_, Problem>((reader.boxed(&one.left)?, reader.boxed(&one.right)?))
                };
                match one.operator {
                    LogicalOperator::And => {
                        let (left, right) = sides(self)?;
                        Kind::And(left, right)
                    }
                    LogicalOperator::Or => {
                        let (left, right) = sides(self)?;
                        Kind::Or(left, right)
                    }
                    LogicalOperator::Coalesce => {
                        return refuse("`??` is not read; a `number` is never missing");
                    }
                }
            }
            Expression::ConditionalExpression(one) => Kind::If(
                self.boxed(&one.test)?,
                self.boxed(&one.consequent)?,
                self.boxed(&one.alternate)?,
            ),
            Expression::CallExpression(call) => self.call(call)?,
            Expression::StringLiteral(_) | Expression::TemplateLiteral(_) => {
                return refuse(
                    "text is not read; use numbers, such as 1, 2 and 3 for three choices",
                );
            }
            Expression::BigIntLiteral(_) => return refuse("`bigint` is not read; use `number`"),
            Expression::NullLiteral(_) => return refuse("`null` is not read"),
            Expression::ObjectExpression(_) => {
                return refuse("objects are not read; write a function for each value");
            }
            Expression::ArrayExpression(_) => return refuse("arrays are not read"),
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => {
                return refuse(
                    "a function inside a function is not read; move it to the top of the file",
                );
            }
            Expression::AssignmentExpression(_) | Expression::UpdateExpression(_) => {
                return refuse(
                    "changing a variable is not read; give the new value its own `const`",
                );
            }
            Expression::TSAsExpression(_)
            | Expression::TSTypeAssertion(_)
            | Expression::TSSatisfiesExpression(_)
            | Expression::TSNonNullExpression(_) => {
                return refuse("type assertions (`as`, `!`) are not read; leave it out");
            }
            Expression::StaticMemberExpression(_)
            | Expression::ComputedMemberExpression(_)
            | Expression::ChainExpression(_) => {
                return refuse(
                    "`.` and `[ ]` are not read; give each value its own input or `const`",
                );
            }
            Expression::NewExpression(_) => return refuse("`new` is not read"),
            Expression::AwaitExpression(_) => return refuse("`await` is not read"),
            _ => return refuse("this expression is not read"),
        })
    }

    fn number(&self, value: f64, span: Span) -> Read<i64> {
        if value.fract() != 0.0 {
            return Err(self.problem(
                span,
                "fractions are not read; for 9% write `Math.floor((amount * 9) / 100)`",
            ));
        }
        if value.abs() > LIMIT as f64 {
            return Err(self.problem(
                span,
                format!("this number is past {LIMIT}, the largest `number` counts exactly"),
            ));
        }
        Ok(value as i64)
    }

    fn call(&self, call: &oxc_ast::ast::CallExpression<'_>) -> Read<Kind> {
        let refuse = |what: String| Err(self.problem(call.span, what));
        if call.optional || call.type_arguments.is_some() {
            return refuse("this call is not read; write `name(...)`".into());
        }
        let mut items = Vec::with_capacity(call.arguments.len());
        for argument in &call.arguments {
            match argument {
                Argument::SpreadElement(_) => {
                    return refuse("`...` in a call is not read; write each value".into());
                }
                other => items.push(
                    other
                        .as_expression()
                        .ok_or_else(|| self.problem(call.span, "this call is not read"))?,
                ),
            }
        }
        let (object, name) = match plain(&call.callee) {
            Expression::Identifier(name) => {
                let args = items
                    .iter()
                    .map(|item| self.expr(item))
                    .collect::<Read<_>>()?;
                return Ok(Kind::Call(name.name.to_string(), args));
            }
            Expression::StaticMemberExpression(member) if !member.optional => {
                match &member.object {
                    Expression::Identifier(object) => {
                        (object.name.as_str(), member.property.name.as_str())
                    }
                    _ => return refuse("only plain functions and `Math` are called".into()),
                }
            }
            _ => return refuse("only plain functions and `Math` are called".into()),
        };
        match (object, name, items.as_slice()) {
            ("Math", "floor" | "ceil", [value]) => match plain(value) {
                Expression::BinaryExpression(one) if one.operator == BinaryOperator::Division => {
                    Ok(Kind::Divide {
                        up: name == "ceil",
                        left: self.boxed(&one.left)?,
                        right: self.boxed(&one.right)?,
                    })
                }
                // Nothing else that is read gives a fraction to round.
                value => Ok(self.expr(value)?.kind),
            },
            ("Math", "min" | "max", [_, ..]) => Ok(Kind::Pick {
                most: name == "max",
                items: items
                    .iter()
                    .map(|item| self.expr(item))
                    .collect::<Read<_>>()?,
            }),
            ("Number", "isInteger" | "isSafeInteger", [value]) => Ok(Kind::IsWhole {
                safe: name == "isSafeInteger",
                value: self.boxed(value)?,
            }),
            _ => refuse(format!(
                "`{object}.{name}` is not read; of `Math` and `Number`, only `Math.floor`, `Math.ceil`, `Math.min`, `Math.max` and `Number.isInteger` are"
            )),
        }
    }
}

const BITS: &str = "operations on bits are not read";

#[derive(Default)]
struct Names(HashSet<String>);

impl<'a> Visit<'a> for Names {
    fn visit_binding_identifier(&mut self, one: &oxc_ast::ast::BindingIdentifier<'a>) {
        self.0.insert(one.name.to_string());
    }
}

/// `value` without the parentheses around it.
fn plain<'a, 'b>(mut value: &'b Expression<'a>) -> &'b Expression<'a> {
    while let Expression::ParenthesizedExpression(inner) = value {
        value = &inner.expression;
    }
    value
}

fn export_name(name: &ModuleExportName<'_>) -> String {
    name.name().to_string()
}

fn throws(step: &Step) -> bool {
    match step {
        Step::Throw => true,
        Step::If { then, other, .. } => then.iter().chain(other).any(throws),
        // A helper called on a line of its own can only be there to throw.
        Step::Call(_) => true,
        Step::Const { .. } | Step::Return(_) => false,
    }
}

/// Whether all a step does is refuse some inputs.
pub(crate) fn only_refuses(step: &Step) -> bool {
    match step {
        Step::Throw | Step::Call(_) => true,
        Step::If { then, other, .. } => then.iter().chain(other).all(only_refuses),
        Step::Const { .. } | Step::Return(_) => false,
    }
}

/// `folder` and the relative `path` from it, without `.` and `..` where they
/// can be left out.
pub(crate) fn joined(folder: &Path, path: &str) -> PathBuf {
    let mut joined = folder.to_path_buf();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if joined.file_name().is_some() => {
                joined.pop();
            }
            part => joined.push(part),
        }
    }
    joined
}
