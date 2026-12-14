use super::error::{SemanticError, SemanticErrorKind};
use super::scope::{ScopeStack, Symbol, SymbolKind};

use crate::ast::*;
use crate::span::{Position, Span};

// Functions that exist in every program. 
// They live in a scope outside the program's own, so a program may define a name of its own that hides one.
// The built-ins that change the list named by their first argument.
#[derive(Clone, Copy)]
enum Mutation {
    Append,
    Pop,
    Other(&'static str),
}

pub const BUILTIN_FUNCTIONS: [(&str, Arity); 76] = [
    ("length", Arity::Exactly(1)),
    ("text", Arity::Exactly(1)),
    ("zeros", Arity::Any),
    ("ones", Arity::Any),
    ("transpose", Arity::Exactly(1)),
    ("sum", Arity::Exactly(1)),
    ("relu", Arity::Exactly(1)),
    ("exp", Arity::Exactly(1)),
    ("ask", Arity::Exactly(1)),
    ("to_i32", Arity::Exactly(1)),
    ("to_f32", Arity::Exactly(1)),
    ("read_file", Arity::Exactly(1)),
    ("write_file", Arity::Exactly(2)),
    ("append_file", Arity::Exactly(2)),
    ("file_exists", Arity::Exactly(1)),
    ("append", Arity::Exactly(2)),
    ("split", Arity::Exactly(2)),
    ("join", Arity::Exactly(2)),
    ("lines", Arity::Exactly(1)),
    ("read_lines", Arity::Exactly(1)),
    ("write_lines", Arity::Exactly(2)),
    ("some", Arity::Exactly(1)),
    ("none", Arity::Exactly(0)),
    ("ok", Arity::Exactly(1)),
    ("fail", Arity::Exactly(1)),
    ("is_some", Arity::Exactly(1)),
    ("is_none", Arity::Exactly(1)),
    ("is_ok", Arity::Exactly(1)),
    ("is_fail", Arity::Exactly(1)),
    ("unwrap", Arity::Exactly(1)),
    ("unwrap_or", Arity::Exactly(2)),
    ("error_of", Arity::Exactly(1)),
    ("try_to_i32", Arity::Exactly(1)),
    ("try_to_f32", Arity::Exactly(1)),
    ("try_ask", Arity::Exactly(1)),
    ("try_read_file", Arity::Exactly(1)),
    ("try_read_lines", Arity::Exactly(1)),
    ("try_write_file", Arity::Exactly(2)),
    ("try_append_file", Arity::Exactly(2)),
    ("try_write_lines", Arity::Exactly(2)),
    ("first", Arity::Exactly(1)),
    ("last", Arity::Exactly(1)),
    ("pop", Arity::Exactly(1)),
    ("remove_at", Arity::Exactly(2)),
    ("try_remove_at", Arity::Exactly(2)),
    ("insert_at", Arity::Exactly(3)),
    ("contains", Arity::Exactly(2)),
    ("index_of", Arity::Exactly(2)),
    ("slice", Arity::Exactly(3)),
    ("sort", Arity::Exactly(1)),
    ("reverse", Arity::Exactly(1)),
    ("sorted", Arity::Exactly(1)),
    ("reversed", Arity::Exactly(1)),
    ("extend", Arity::Exactly(2)),
    ("sort_by", Arity::Exactly(2)),
    ("sorted_by", Arity::Exactly(2)),
    ("sort_with", Arity::Exactly(2)),
    ("sorted_with", Arity::Exactly(2)),
    ("min", Arity::Exactly(1)),
    ("max", Arity::Exactly(1)),
    ("count", Arity::Exactly(2)),
    ("unique", Arity::Exactly(1)),
    ("map", Arity::Exactly(2)),
    ("filter", Arity::Exactly(2)),
    ("reduce", Arity::Exactly(3)),
    ("min_by", Arity::Exactly(2)),
    ("max_by", Arity::Exactly(2)),
    ("for_each", Arity::Exactly(2)),
    ("any", Arity::Exactly(2)),
    ("all", Arity::Exactly(2)),
    ("flat_map", Arity::Exactly(2)),
    ("zip_with", Arity::Exactly(3)),
    ("zip", Arity::Exactly(2)),
    ("enumerate", Arity::Exactly(1)),
    ("take", Arity::Exactly(2)),
    ("drop", Arity::Exactly(2)),
];

#[derive(Clone, Copy)]
pub enum Arity {
    Exactly(usize),
    Any,
}

// Checks names, mutability, `return` placement, and calls.
// All errors found are returned, sorted by position.
pub fn analyze(program: &Program) -> Result<(), Vec<SemanticError>> {
    let mut resolver = Resolver {
        scopes: ScopeStack::new(),
        errors: Vec::new(),
        function_depth: 0,
        loop_depth: 0,
        lambda_start: None,
    };

    resolver.scopes.push(false);

    for (name, arity) in BUILTIN_FUNCTIONS {
        let symbol = Symbol {
            kind: match arity {
                Arity::Exactly(arity) => SymbolKind::Function { arity },
                Arity::Any => SymbolKind::VariadicFunction,
            },
            span: Span::empty(Position {
                offset: 0,
                line: 1,
                column: 1,
            }),
        };

        let _ = resolver.scopes.declare(name, symbol);
    }

    resolver.scopes.push(false);
    resolver.visit_statements(&program.statements);
    resolver.scopes.pop();
    resolver.scopes.pop();

    if resolver.errors.is_empty() {
        Ok(())
    } else {
        let mut errors = resolver.errors;

        errors.sort_by_key(|error| error.span.start.offset);

        Err(errors)
    }
}

struct Resolver {
    scopes: ScopeStack<Symbol>,
    errors: Vec<SemanticError>,
    function_depth: usize,
    loop_depth: usize, // How many loops enclose the statement being visited, within the current function.
    lambda_start: Option<usize>, // The index of the first scope inside the innermost lambda; variables found in an earlier scope are copies there and cannot be changed.
}

impl Resolver {
    fn is_captured(&self, name: &str) -> bool {
        match (self.lambda_start, self.scopes.lookup(name)) {
            (Some(start), Some(found)) => found.depth < start,
            _ => false,
        }
    }

    fn error(&mut self, kind: SemanticErrorKind, span: Span) {
        self.errors.push(SemanticError::new(kind, span));
    }

    fn declare(&mut self, identifier: &Identifier, kind: SymbolKind) {
        let symbol = Symbol {
            kind,
            span: identifier.span,
        };

        if let Err(previous) = self.scopes.declare(&identifier.name, symbol) {
            self.error(
                SemanticErrorKind::AlreadyDeclared {
                    name: identifier.name.clone(),
                    previous: previous.span,
                },
                identifier.span,
            );
        }
    }

    // Functions are visible in their whole scope, so their names are declared before any statement of that scope is checked.
    fn visit_statements(&mut self, statements: &[Statement]) {
        for statement in statements {
            match statement {
                Statement::FunctionDefinition(function) => self.declare(
                    &function.name,
                    SymbolKind::Function {
                        arity: function.parameters.len(),
                    },
                ),
                Statement::StructDefinition(node) => self.declare(&node.name, SymbolKind::Struct),
                _ => {}
            }
        }

        for statement in statements {
            self.visit_statement(statement);
        }
    }

    // Runs `body` inside a new scope.
    fn in_scope(&mut self, function_boundary: bool, body: impl FnOnce(&mut Self)) {
        self.scopes.push(function_boundary);
        body(self);
        self.scopes.pop();
    }

    fn visit_statement(&mut self, statement: &Statement) {
        match statement {
            Statement::VariableDeclaration(node) => {
                // The value is checked first, so `let x be x` does not see the new `x`.
                self.visit_expression(&node.value);
                self.declare(
                    &node.name,
                    SymbolKind::Variable {
                        mutable: node.mutable,
                    },
                );
            }
            Statement::ConstantDeclaration(node) => {
                self.visit_expression(&node.value);
                self.declare(&node.name, SymbolKind::Constant);
            }
            Statement::Assignment(node) => {
                self.visit_assignment(node);

                for step in &node.path {
                    if let Accessor::Index(index) = step {
                        self.visit_expression(index);
                    }
                }

                self.visit_expression(&node.value);
            }
            Statement::FunctionDefinition(node) => self.visit_function(node),
            Statement::StructDefinition(node) => {
                // Scope 0 holds the built-ins and scope 1 the program.
                if self.scopes.depth() != 2 {
                    self.error(SemanticErrorKind::StructNotAtTopLevel, node.span);
                }
            }
            Statement::Conditional(node) => {
                for branch in &node.branches {
                    self.visit_expression(&branch.condition);
                    self.in_scope(false, |this| this.visit_statements(&branch.body.statements));
                }

                if let Some(body) = &node.else_body {
                    self.in_scope(false, |this| this.visit_statements(&body.statements));
                }
            }
            Statement::Match(node) => {
                self.visit_expression(&node.scrutinee);

                for case in &node.cases {
                    self.visit_pattern(&case.pattern);
                    self.in_scope(false, |this| {
                        this.declare_pattern(&case.pattern, false);
                        this.visit_statements(&case.body.statements);
                    });
                }
            }
            Statement::Destructuring(node) => {
                // The value is read before the new names exist: `let (a, b) be (b, a)`.
                self.visit_expression(&node.value);
                self.visit_pattern(&node.pattern);
                self.declare_pattern(&node.pattern, node.mutable);
            }
            Statement::ForLoop(node) => {
                self.visit_expression(&node.iterable);
                self.loop_depth += 1;
                self.in_scope(false, |this| {
                    match &node.target {
                        LoopTarget::Variable(variable) => {
                            this.declare(variable, SymbolKind::Variable { mutable: false })
                        }
                        LoopTarget::Pattern(pattern) => {
                            this.visit_pattern(pattern);
                            this.declare_pattern(pattern, false);
                        }
                    }
                    this.visit_statements(&node.body.statements);
                });
                self.loop_depth -= 1;
            }
            Statement::WhileLoop(node) => {
                self.visit_expression(&node.condition);
                self.loop_depth += 1;
                self.in_scope(false, |this| this.visit_statements(&node.body.statements));
                self.loop_depth -= 1;
            }
            Statement::Break(node) => {
                if self.loop_depth == 0 {
                    self.error(SemanticErrorKind::BreakOutsideLoop, node.span);
                }
            }
            Statement::Continue(node) => {
                if self.loop_depth == 0 {
                    self.error(SemanticErrorKind::ContinueOutsideLoop, node.span);
                }
            }
            Statement::Return(node) => {
                if self.function_depth == 0 {
                    self.error(SemanticErrorKind::ReturnOutsideFunction, node.span);
                }

                if let Some(value) = &node.value {
                    self.visit_expression(value);
                }
            }
            Statement::Show(node) => self.visit_expression(&node.value),
            Statement::Import(node) => self.visit_import(node),
            Statement::Expression(node) => self.visit_expression(&node.expression),
        }
    }

    fn visit_function(&mut self, function: &FunctionDefinition) {
        // Parameters and the body share one scope, so a body cannot redeclare a parameter.
        self.in_scope(true, |this| {
            for parameter in &function.parameters {
                this.declare(&parameter.name, SymbolKind::Variable { mutable: false });
            }

            // A loop around the definition does not reach into the function body.
            let outer_loops = std::mem::replace(&mut this.loop_depth, 0);

            this.function_depth += 1;
            this.visit_statements(&function.body.statements);
            this.function_depth -= 1;
            this.loop_depth = outer_loops;
        });
    }

    // `use a.b` introduces the module name `a`. Importing it twice is harmless.
    fn visit_import(&mut self, import: &ImportStatement) {
        let module = &import.path[0];

        if let Some(existing) = self.scopes.get_in_current(&module.name) {
            if existing.kind == SymbolKind::Module {
                return;
            }
        }

        self.declare(module, SymbolKind::Module);
    }

    fn visit_assignment(&mut self, assignment: &Assignment) {
        let Some(symbol) = self.resolve(&assignment.target) else {
            return;
        };

        let name = assignment.target.name.clone();

        let kind = match symbol.kind {
            SymbolKind::Variable { mutable: true } => {
                if self.is_captured(&assignment.target.name) {
                    self.error(
                        SemanticErrorKind::CannotChangeCapturedVariable { name },
                        assignment.target.span,
                    );
                }

                return;
            }
            SymbolKind::Variable { mutable: false } => {
                SemanticErrorKind::AssignToImmutable { name }
            }
            SymbolKind::Constant => SemanticErrorKind::AssignToConstant { name },
            SymbolKind::Function { .. }
            | SymbolKind::VariadicFunction
            | SymbolKind::Module
            | SymbolKind::Struct => SemanticErrorKind::AssignToNonVariable { name },
        };

        self.error(kind, assignment.target.span);
    }

    // Looks a name up and reports undefined names and outer variables used inside functions. 
    // Returns the symbol only when the use is legal.
    fn resolve(&mut self, identifier: &Identifier) -> Option<Symbol> {
        let Some(lookup) = self.scopes.lookup(&identifier.name) else {
            self.error(
                SemanticErrorKind::UndefinedName {
                    name: identifier.name.clone(),
                },
                identifier.span,
            );

            return None;
        };

        if lookup.crossed_function && matches!(lookup.symbol.kind, SymbolKind::Variable { .. }) {
            self.error(
                SemanticErrorKind::OuterVariableInFunction {
                    name: identifier.name.clone(),
                },
                identifier.span,
            );

            return None;
        }

        Some(lookup.symbol)
    }

    fn visit_expression(&mut self, expression: &Expression) {
        match expression {
            Expression::Literal(_) => {}
            Expression::Identifier(identifier) => {
                if let Some(symbol) = self.resolve(identifier) {
                    if symbol.kind == SymbolKind::Struct {
                        self.error(
                            SemanticErrorKind::StructUsedAsValue {
                                name: identifier.name.clone(),
                            },
                            identifier.span,
                        );
                    }
                }
            }
            Expression::Tuple(node) => {
                for element in &node.elements {
                    self.visit_expression(element);
                }
            }
            Expression::Field(node) => self.visit_expression(&node.target),
            Expression::Struct(node) => {
                if let Some(symbol) = self.resolve(&node.name) {
                    if symbol.kind != SymbolKind::Struct {
                        self.error(
                            SemanticErrorKind::NotAStruct {
                                name: node.name.name.clone(),
                            },
                            node.name.span,
                        );
                    }
                }

                for field in &node.fields {
                    self.visit_expression(&field.value);
                }
            }
            Expression::Unary(node) => self.visit_expression(&node.operand),
            Expression::Binary(node) => {
                self.visit_expression(&node.left);
                self.visit_expression(&node.right);
            }
            Expression::Call(node) => self.visit_call(node),
            Expression::Index(node) => {
                self.visit_expression(&node.target);
                self.visit_expression(&node.index);
            }
            Expression::Grouping(node) => self.visit_expression(&node.expression),
            Expression::Range(node) => {
                self.visit_expression(&node.start);
                self.visit_expression(&node.end);
            }
            Expression::Array(node) => {
                for element in &node.elements {
                    self.visit_expression(element);
                }
            }
            Expression::Lambda(node) => self.visit_lambda(node),
            Expression::Interpolated(node) => {
                for part in &node.parts {
                    if let StringPart::Expression(expression) = part {
                        self.visit_expression(expression);
                    }
                }
            }
        }
    }

    // Declares the names of a pattern; a name used twice in one pattern is reported once.
    fn declare_pattern(&mut self, pattern: &Pattern, mutable: bool) {
        let mut seen: Vec<&str> = Vec::new();

        for binding in pattern.bindings() {
            if seen.contains(&binding.name.as_str()) {
                self.error(
                    SemanticErrorKind::DuplicatePatternBinding {
                        name: binding.name.clone(),
                    },
                    binding.span,
                );

                continue;
            }

            seen.push(&binding.name);
            self.declare(binding, SymbolKind::Variable { mutable });
        }
    }

    // `Point(x: a)` in a pattern must name a struct.
    fn visit_pattern(&mut self, pattern: &Pattern) {
        match &pattern.kind {
            PatternKind::Wildcard | PatternKind::None | PatternKind::Binding(_) => {}
            PatternKind::Some(inner) | PatternKind::Ok(inner) | PatternKind::Fail(inner) => {
                self.visit_pattern(inner)
            }
            PatternKind::Tuple(items) => {
                for item in items {
                    self.visit_pattern(item);
                }
            }
            PatternKind::Struct { name, fields } => {
                match self.resolve(name) {
                    Some(symbol) if symbol.kind != SymbolKind::Struct => self.error(
                        SemanticErrorKind::NotAStruct {
                            name: name.name.clone(),
                        },
                        name.span,
                    ),
                    _ => {}
                }

                for field in fields {
                    self.visit_pattern(&field.pattern);
                }
            }
        }
    }

    fn visit_lambda(&mut self, node: &LambdaExpression) {
        // The name of a lambda is visible inside its body only. 
        // The parameters live in a scope of their own, and the body sees the variables around the lambda, which the closure copies when it is made.
        let outer_start = self.lambda_start.replace(self.scopes.depth());

        self.in_scope(false, |this| {
            if let Some(name) = &node.name {
                this.declare(
                    name,
                    SymbolKind::Function {
                        arity: node.parameters.len(),
                    },
                );
            }

            this.in_scope(false, |this| {
                for parameter in &node.parameters {
                    this.declare(&parameter.name, SymbolKind::Variable { mutable: false });
                }

                match &node.body {
                    LambdaBody::Expression(body) => this.visit_expression(body),
                    LambdaBody::Block(block) => {
                        let outer_loops = std::mem::replace(&mut this.loop_depth, 0);

                        this.function_depth += 1;
                        this.visit_statements(&block.statements);
                        this.function_depth -= 1;
                        this.loop_depth = outer_loops;
                    }
                }
            });
        });

        self.lambda_start = outer_start;
    }

    fn visit_call(&mut self, call: &FunctionCall) {
        if let Expression::Identifier(callee) = call.callee.as_ref() {
            if let Some(symbol) = self.resolve(callee) {
                match symbol.kind {
                    SymbolKind::Function { arity } if arity != call.arguments.len() => {
                        self.error(
                            SemanticErrorKind::WrongArgumentCount {
                                name: callee.name.clone(),
                                expected: arity,
                                found: call.arguments.len(),
                            },
                            call.span,
                        );
                    }
                    SymbolKind::Function { .. }
                    | SymbolKind::VariadicFunction
                    | SymbolKind::Variable { .. } => {}
                    SymbolKind::Struct => self.error(
                        SemanticErrorKind::StructNeedsFieldNames {
                            name: callee.name.clone(),
                        },
                        call.span,
                    ),
                    _ => self.error(
                        SemanticErrorKind::NotCallable {
                            name: callee.name.clone(),
                        },
                        callee.span,
                    ),
                }
            }
        } else {
            self.visit_expression(&call.callee);
        }

        // `append(xs, v)` and `pop(xs)` change `xs`, so `xs` must be the name of a `var`.
        let mutation = match call.callee.as_ref() {
            Expression::Identifier(callee)
                if self
                    .scopes
                    .lookup(&callee.name)
                    .is_some_and(|found| found.symbol.is_builtin()) =>
            {
                match (callee.name.as_str(), call.arguments.len()) {
                    ("append", 2) => Some(Mutation::Append),
                    ("pop", 1) => Some(Mutation::Pop),
                    ("remove_at", 2) => Some(Mutation::Other("remove_at")),
                    ("try_remove_at", 2) => Some(Mutation::Other("try_remove_at")),
                    ("insert_at", 3) => Some(Mutation::Other("insert_at")),
                    ("sort", 1) => Some(Mutation::Other("sort")),
                    ("reverse", 1) => Some(Mutation::Other("reverse")),
                    ("extend", 2) => Some(Mutation::Other("extend")),
                    ("sort_by", 2) => Some(Mutation::Other("sort_by")),
                    ("sort_with", 2) => Some(Mutation::Other("sort_with")),
                    _ => None,
                }
            }
            _ => None,
        };

        for (index, argument) in call.arguments.iter().enumerate() {
            match mutation {
                Some(kind) if index == 0 => self.visit_mutated_target(argument, kind),
                _ => self.visit_expression(argument),
            }
        }
    }

    fn visit_mutated_target(&mut self, target: &Expression, kind: Mutation) {
        let Some((identifier, indices)) = target.as_place() else {
            self.visit_expression(target);
            self.error(
                match kind {
                    Mutation::Append => SemanticErrorKind::AppendTargetNotVariable,
                    Mutation::Pop => SemanticErrorKind::PopTargetNotVariable,
                    Mutation::Other(function) => {
                        SemanticErrorKind::MutationTargetNotVariable { function }
                    }
                },
                target.span(),
            );

            return;
        };

        for step in indices {
            if let PlaceStep::Index(index) = step {
                self.visit_expression(index);
            }
        }

        let Some(symbol) = self.resolve(identifier) else {
            return;
        };

        if symbol.kind == (SymbolKind::Variable { mutable: true })
            && self.is_captured(&identifier.name)
        {
            self.error(
                SemanticErrorKind::CannotChangeCapturedVariable {
                    name: identifier.name.clone(),
                },
                identifier.span,
            );
        } else if symbol.kind != (SymbolKind::Variable { mutable: true }) {
            let name = identifier.name.clone();

            self.error(
                match kind {
                    Mutation::Append => SemanticErrorKind::AppendToImmutable { name },
                    Mutation::Pop => SemanticErrorKind::PopFromImmutable { name },
                    Mutation::Other(function) => {
                        SemanticErrorKind::MutateImmutable { function, name }
                    }
                },
                identifier.span,
            );
        }
    }
}