use super::error::{SemanticError, SemanticErrorKind};
use super::resolver::analyze;
use super::scope::ScopeStack;
use super::types::Type;

use crate::ast::*;
use crate::span::Span;

// Runs name resolution and, only if it finds no error, type checking.
// Types of unresolved names would be meaningless.
pub fn check(program: &Program) -> Result<(), Vec<SemanticError>> {
    analyze(program)?;
    check_types(program)
}

// Type checking alone. It expects names to be valid; 
// a name it cannot find is skipped silently (see `check` for the full pipeline).
pub fn check_types(program: &Program) -> Result<(), Vec<SemanticError>> {
    let mut checker = Checker {
        scopes: ScopeStack::new(),
        errors: Vec::new(),
        return_type: None,
    };

    checker.scopes.push(false);
    checker.check_statements(&program.statements);
    checker.scopes.pop();

    if checker.errors.is_empty() {
        Ok(())
    } else {
        let mut errors = checker.errors;

        errors.sort_by_key(|error| error.span.start.offset);

        Err(errors)
    }
}

#[derive(Clone)]
enum Entry {
    Value(Type),
    Function { params: Vec<Type>, ret: Type },
    Module,
}

struct Checker {
    scopes: ScopeStack<Entry>,
    errors: Vec<SemanticError>,
    return_type: Option<Type>, // The declared return type of the function being checked.
}

impl Checker {
    fn error(&mut self, kind: SemanticErrorKind, span: Span) {
        self.errors.push(SemanticError::new(kind, span));
    }

    fn declare(&mut self, name: &str, entry: Entry) {
        let _ = self.scopes.declare(name, entry); // Duplicates were already reported by name resolution.
    }

    fn in_scope(&mut self, function_boundary: bool, body: impl FnOnce(&mut Self)) {
        self.scopes.push(function_boundary);
        body(self);
        self.scopes.pop();
    }

    // Reports a mismatch unless either side is already an error.
    fn expect(&mut self, expected: Type, found: Type, span: Span) {
        if expected != Type::Error && found != Type::Error && expected != found {
            self.error(SemanticErrorKind::TypeMismatch { expected, found }, span);
        }
    }

    fn resolve_type(&mut self, type_expression: &TypeExpression) -> Type {
        match type_expression {
            TypeExpression::Named(named) => match named.name.as_str() {
                "i32" => Type::I32,
                "f32" => Type::F32,
                "bool" => Type::Bool,
                "String" => Type::String,
                "char" => Type::Char,
                other => {
                    self.error(
                        SemanticErrorKind::UnknownType {
                            name: other.to_string(),
                        },
                        named.span,
                    );
                    Type::Error
                }
            },
            TypeExpression::Generic(generic) => {
                self.error(
                    SemanticErrorKind::UnsupportedType {
                        name: generic.name.clone(),
                    },
                    generic.span,
                );
                Type::Error
            }
        }
    }

    // ---- statements ----

    fn check_statements(&mut self, statements: &[Statement]) {
        // Signatures are read first so functions can be used before their definition.
        for statement in statements {
            if let Statement::FunctionDefinition(function) = statement {
                let params = function
                    .parameters
                    .iter()
                    .map(|parameter| self.resolve_type(&parameter.type_annotation))
                    .collect();
                let ret = match &function.return_type {
                    Some(type_expression) => self.resolve_type(type_expression),
                    None => Type::Unit,
                };

                self.declare(&function.name.name, Entry::Function { params, ret });
            }
        }

        for statement in statements {
            self.check_statement(statement);
        }
    }

    fn check_statement(&mut self, statement: &Statement) {
        match statement {
            Statement::VariableDeclaration(node) => {
                let found = self.value_type(&node.value);

                let declared = match &node.type_annotation {
                    Some(type_expression) => {
                        let expected = self.resolve_type(type_expression);

                        self.expect(expected, found, node.value.span());

                        expected
                    }
                    None => found,
                };

                self.declare(&node.name.name, Entry::Value(declared));
            }
            Statement::ConstantDeclaration(node) => {
                let value = self.value_type(&node.value);

                self.declare(&node.name.name, Entry::Value(value));
            }
            Statement::Assignment(node) => {
                let value = self.value_type(&node.value);

                if let Some(lookup) = self.scopes.lookup(&node.target.name) {
                    if let Entry::Value(target) = lookup.symbol {
                        self.expect(target, value, node.value.span());
                    }
                }
            }
            Statement::FunctionDefinition(node) => self.check_function(node),
            Statement::Conditional(node) => {
                for branch in &node.branches {
                    self.check_condition(&branch.condition);
                    self.in_scope(false, |this| this.check_statements(&branch.body.statements));
                }

                if let Some(body) = &node.else_body {
                    self.in_scope(false, |this| this.check_statements(&body.statements));
                }
            }
            Statement::ForLoop(node) => {
                let iterable = self.value_type(&node.iterable);

                let variable = match iterable {
                    Type::Range => Type::I32,
                    Type::Error => Type::Error,
                    other => {
                        self.error(
                            SemanticErrorKind::NotIterable { found: other },
                            node.iterable.span(),
                        );
                        Type::Error
                    }
                };

                self.in_scope(false, |this| {
                    this.declare(&node.variable.name, Entry::Value(variable));
                    this.check_statements(&node.body.statements);
                });
            }
            Statement::WhileLoop(node) => {
                self.check_condition(&node.condition);
                self.in_scope(false, |this| this.check_statements(&node.body.statements));
            }
            Statement::Return(node) => self.check_return(node),
            Statement::Show(node) => {
                self.value_type(&node.value);
            }
            Statement::Import(node) => {
                // Only the first segment names a module in scope.
                if self.scopes.get_in_current(&node.path[0].name).is_none() {
                    self.declare(&node.path[0].name, Entry::Module);
                }
            }
            Statement::Expression(node) => {
                self.check_expression(&node.expression); // The only place where a call that returns nothing is allowed.
            }
        }
    }

    fn check_function(&mut self, function: &FunctionDefinition) {
        // The signature was stored when the scope was entered.
        let Some(Entry::Function { params, ret }) = self.scopes.get_in_current(&function.name.name)
        else {
            return;
        };

        let outer_return = self.return_type.replace(ret);

        self.in_scope(true, |this| {
            for (parameter, ty) in function.parameters.iter().zip(params) {
                this.declare(&parameter.name.name, Entry::Value(ty));
            }

            this.check_statements(&function.body.statements);
        });

        self.return_type = outer_return;
    }

    fn check_return(&mut self, node: &ReturnStatement) {
        let Some(expected) = self.return_type else {
            return; // `return` outside a function is a name-resolution error.
        };

        match (&node.value, expected) {
            (None, Type::Unit | Type::Error) => {}
            (None, expected) => {
                self.error(
                    SemanticErrorKind::MissingReturnValue { expected },
                    node.span,
                );
            }
            (Some(value), Type::Unit) => {
                self.value_type(value);
                self.error(SemanticErrorKind::ReturnValueInVoidFunction, value.span());
            }
            (Some(value), expected) => {
                let found = self.value_type(value);

                if expected != Type::Error && found != Type::Error && expected != found {
                    self.error(
                        SemanticErrorKind::ReturnTypeMismatch { expected, found },
                        value.span(),
                    );
                }
            }
        }
    }

    fn check_condition(&mut self, condition: &Expression) {
        let found = self.value_type(condition);

        if found != Type::Bool && found != Type::Error {
            self.error(
                SemanticErrorKind::ConditionNotBool { found },
                condition.span(),
            );
        }
    }

    // ---- expressions ----

    // Like `check_expression`, but a call that returns nothing is an error here.
    fn value_type(&mut self, expression: &Expression) -> Type {
        let found = self.check_expression(expression);

        if found == Type::Unit {
            self.error(SemanticErrorKind::VoidValue, expression.span());
            Type::Error
        } else {
            found
        }
    }

    fn check_expression(&mut self, expression: &Expression) -> Type {
        match expression {
            Expression::Literal(node) => self.check_literal(node),
            Expression::Identifier(node) => match self.scopes.lookup(&node.name) {
                Some(lookup) => match lookup.symbol {
                    Entry::Value(ty) => ty,
                    Entry::Function { .. } | Entry::Module => {
                        self.error(
                            SemanticErrorKind::NotAValue {
                                name: node.name.clone(),
                            },
                            node.span,
                        );
                        Type::Error
                    }
                },
                None => Type::Error,
            },
            Expression::Unary(node) => self.check_unary(node),
            Expression::Binary(node) => self.check_binary(node),
            Expression::Call(node) => self.check_call(node),
            Expression::Grouping(node) => self.value_type(&node.expression),
            Expression::Range(node) => {
                for bound in [&node.start, &node.end] {
                    let found = self.value_type(bound);

                    if found != Type::I32 && found != Type::Error {
                        self.error(
                            SemanticErrorKind::RangeBoundNotInteger { found },
                            bound.span(),
                        );
                    }
                }

                Type::Range
            }
            Expression::Array(node) => {
                for element in &node.elements {
                    self.value_type(element);
                }

                self.error(
                    SemanticErrorKind::UnsupportedFeature {
                        feature: "array values",
                    },
                    node.span,
                );

                Type::Error
            }
        }
    }

    fn check_literal(&mut self, node: &LiteralExpression) -> Type {
        match &node.value {
            Literal::Integer(value) => {
                if *value > i64::from(i32::MAX) {
                    self.error(SemanticErrorKind::IntegerLiteralOutOfRange, node.span);
                }

                Type::I32
            }
            Literal::Float(value) => {
                if (*value as f32).is_infinite() {
                    self.error(SemanticErrorKind::FloatLiteralOutOfRange, node.span);
                }

                Type::F32
            }
            Literal::Boolean(_) => Type::Bool,
            Literal::String(_) => Type::String,
            Literal::Char(_) => Type::Char,
        }
    }

    fn check_unary(&mut self, node: &UnaryExpression) -> Type {
        // `-2147483648` is a valid i32 even though `2147483648` alone is not.
        if node.operator == UnaryOperator::Negate {
            if let Expression::Literal(LiteralExpression {
                value: Literal::Integer(value),
                ..
            }) = node.operand.as_ref()
            {
                if *value == i64::from(i32::MAX) + 1 {
                    return Type::I32;
                }
            }
        }

        let operand = self.value_type(&node.operand);

        let (operator, allowed) = match node.operator {
            UnaryOperator::Negate => ("-", operand.is_numeric()),
            UnaryOperator::Not => ("not", operand == Type::Bool),
        };

        if operand == Type::Error {
            return if node.operator == UnaryOperator::Not {
                Type::Bool
            } else {
                Type::Error
            };
        }

        if !allowed {
            self.error(
                SemanticErrorKind::InvalidOperandType {
                    operator,
                    found: operand,
                },
                node.span,
            );

            return if node.operator == UnaryOperator::Not {
                Type::Bool
            } else {
                Type::Error
            };
        }

        operand
    }

    fn check_binary(&mut self, node: &BinaryExpression) -> Type {
        use BinaryOperator::*;

        let left = self.value_type(&node.left);
        let right = self.value_type(&node.right);
        let operator = operator_text(node.operator);
        let has_error = left == Type::Error || right == Type::Error;

        // Comparisons and logical operators always produce bool, so later checks (such as a `when` condition) still work after an operand error.
        match node.operator {
            And | Or => {
                if !has_error && !(left == Type::Bool && right == Type::Bool) {
                    self.operand_error(operator, left, right, node.span);
                }

                Type::Bool
            }
            Add | Subtract | Multiply | Divide | Modulo => {
                if has_error {
                    return Type::Error;
                }

                if left == right && left.is_numeric() {
                    left
                } else {
                    self.operand_error(operator, left, right, node.span);
                    Type::Error
                }
            }
            MatrixMultiply => {
                if !has_error {
                    self.error(
                        SemanticErrorKind::UnsupportedFeature {
                            feature: "matrix multiplication `@` (it needs tensor types)",
                        },
                        node.span,
                    );
                }

                Type::Error
            }
            Equal | NotEqual => {
                let comparable = matches!(
                    left,
                    Type::I32 | Type::F32 | Type::Bool | Type::String | Type::Char
                );

                if !has_error && !(left == right && comparable) {
                    self.operand_error(operator, left, right, node.span);
                }

                Type::Bool
            }
            Greater | Less | GreaterEqual | LessEqual => {
                let ordered = left.is_numeric() || left == Type::Char;

                if !has_error && !(left == right && ordered) {
                    self.operand_error(operator, left, right, node.span);
                }

                Type::Bool
            }
        }
    }

    fn operand_error(&mut self, operator: &'static str, left: Type, right: Type, span: Span) {
        let kind = if left == right {
            SemanticErrorKind::InvalidOperandType {
                operator,
                found: left,
            }
        } else {
            SemanticErrorKind::MismatchedOperands {
                operator,
                left,
                right,
            }
        };

        self.error(kind, span);
    }

    fn check_call(&mut self, call: &FunctionCall) -> Type {
        let signature = match call.callee.as_ref() {
            Expression::Identifier(callee) => match self.scopes.lookup(&callee.name) {
                Some(lookup) => match lookup.symbol {
                    Entry::Function { params, ret } => Some((callee.name.clone(), params, ret)),
                    Entry::Value(found) => {
                        self.error(
                            SemanticErrorKind::ExpressionNotCallable { found },
                            callee.span,
                        );
                        None
                    }
                    Entry::Module => {
                        self.error(
                            SemanticErrorKind::NotCallable {
                                name: callee.name.clone(),
                            },
                            callee.span,
                        );
                        None
                    }
                },
                None => None,
            },
            other => {
                let found = self.value_type(other);

                if found != Type::Error {
                    self.error(
                        SemanticErrorKind::ExpressionNotCallable { found },
                        other.span(),
                    );
                }

                None
            }
        };

        let arguments: Vec<Type> = call
            .arguments
            .iter()
            .map(|argument| self.value_type(argument))
            .collect();

        let Some((name, params, ret)) = signature else {
            return Type::Error;
        };

        // A wrong number of arguments is a name-resolution error; compare the ones present.
        for (index, ((expected, found), argument)) in params
            .iter()
            .zip(&arguments)
            .zip(&call.arguments)
            .enumerate()
        {
            if *expected != Type::Error && *found != Type::Error && expected != found {
                self.error(
                    SemanticErrorKind::ArgumentTypeMismatch {
                        function: name.clone(),
                        position: index + 1,
                        expected: *expected,
                        found: *found,
                    },
                    argument.span(),
                );
            }
        }

        ret
    }
}

fn operator_text(operator: BinaryOperator) -> &'static str {
    match operator {
        BinaryOperator::Add => "+",
        BinaryOperator::Subtract => "-",
        BinaryOperator::Multiply => "*",
        BinaryOperator::Divide => "/",
        BinaryOperator::Modulo => "%",
        BinaryOperator::MatrixMultiply => "@",
        BinaryOperator::Equal => "is equal to",
        BinaryOperator::NotEqual => "is not equal to",
        BinaryOperator::Greater => "is greater than",
        BinaryOperator::Less => "is less than",
        BinaryOperator::GreaterEqual => "is at least",
        BinaryOperator::LessEqual => "is at most",
        BinaryOperator::And => "and",
        BinaryOperator::Or => "or",
    }
}