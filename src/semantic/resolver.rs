use super::error::{SemanticError, SemanticErrorKind};
use super::scope::{ScopeStack, Symbol, SymbolKind};

use crate::ast::*;
use crate::span::{Position, Span};

// Functions that exist in every program. 
// They live in a scope outside the program's own, so a program may define a name of its own that hides one.
pub const BUILTIN_FUNCTIONS: [(&str, Arity); 21] = [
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
}

impl Resolver {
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
            if let Statement::FunctionDefinition(function) = statement {
                self.declare(
                    &function.name,
                    SymbolKind::Function {
                        arity: function.parameters.len(),
                    },
                );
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

                for index in &node.indices {
                    self.visit_expression(index);
                }

                self.visit_expression(&node.value);
            }
            Statement::FunctionDefinition(node) => self.visit_function(node),
            Statement::Conditional(node) => {
                for branch in &node.branches {
                    self.visit_expression(&branch.condition);
                    self.in_scope(false, |this| this.visit_statements(&branch.body.statements));
                }

                if let Some(body) = &node.else_body {
                    self.in_scope(false, |this| this.visit_statements(&body.statements));
                }
            }
            Statement::ForLoop(node) => {
                self.visit_expression(&node.iterable);
                self.loop_depth += 1;
                self.in_scope(false, |this| {
                    this.declare(&node.variable, SymbolKind::Variable { mutable: false });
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
            SymbolKind::Variable { mutable: true } => return,
            SymbolKind::Variable { mutable: false } => {
                SemanticErrorKind::AssignToImmutable { name }
            }
            SymbolKind::Constant => SemanticErrorKind::AssignToConstant { name },
            SymbolKind::Function { .. } | SymbolKind::VariadicFunction | SymbolKind::Module => {
                SemanticErrorKind::AssignToNonVariable { name }
            }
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
                self.resolve(identifier);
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
            Expression::Interpolated(node) => {
                for part in &node.parts {
                    if let StringPart::Expression(expression) = part {
                        self.visit_expression(expression);
                    }
                }
            }
        }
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
                    SymbolKind::Function { .. } | SymbolKind::VariadicFunction => {}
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

        // `append(xs, v)` changes `xs`, so `xs` must be the name of a `var`.
        let appends = matches!(call.callee.as_ref(), Expression::Identifier(callee)
            if callee.name == "append"
                && call.arguments.len() == 2
                && self.scopes.lookup("append").is_some_and(|found| found.symbol.is_builtin()));

        for (index, argument) in call.arguments.iter().enumerate() {
            if appends && index == 0 {
                self.visit_append_target(argument);
            } else {
                self.visit_expression(argument);
            }
        }
    }

    fn visit_append_target(&mut self, target: &Expression) {
        let Expression::Identifier(identifier) = target else {
            self.visit_expression(target);
            self.error(SemanticErrorKind::AppendTargetNotVariable, target.span());

            return;
        };

        let Some(symbol) = self.resolve(identifier) else {
            return;
        };

        if symbol.kind != (SymbolKind::Variable { mutable: true }) {
            self.error(
                SemanticErrorKind::AppendToImmutable {
                    name: identifier.name.clone(),
                },
                identifier.span,
            );
        }
    }
}