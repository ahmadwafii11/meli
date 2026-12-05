use std::fmt;

use crate::span::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum SemanticErrorKind {
    UndefinedName {
        name: String,
    },
    AlreadyDeclared {
        name: String,
        previous: Span,
    },
    // `set` on a `let` variable, a parameter, or a loop variable.
    AssignToImmutable {
        name: String,
    },
    AssignToConstant {
        name: String,
    },
    // `set` on a function or a module.
    AssignToNonVariable {
        name: String,
    },
    ReturnOutsideFunction,
    // A function body uses a `let`/`var` declared outside the function.
    OuterVariableInFunction {
        name: String,
    },
    NotCallable {
        name: String,
    },
    WrongArgumentCount {
        name: String,
        expected: usize,
        found: usize,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct SemanticError {
    pub kind: SemanticErrorKind,
    pub span: Span,
}

impl SemanticError {
    pub fn new(kind: SemanticErrorKind, span: Span) -> Self {
        Self { kind, span }
    }
}

impl fmt::Display for SemanticErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SemanticErrorKind::UndefinedName { name } => write!(f, "undefined name `{name}`"),
            SemanticErrorKind::AlreadyDeclared { name, previous } => write!(
                f,
                "`{name}` is already declared in this scope (first declared at line {}, column {})",
                previous.start.line, previous.start.column
            ),
            SemanticErrorKind::AssignToImmutable { name } => {
                write!(
                    f,
                    "cannot assign to `{name}` because it is not declared with `var`"
                )
            }
            SemanticErrorKind::AssignToConstant { name } => {
                write!(f, "cannot assign to constant `{name}`")
            }
            SemanticErrorKind::AssignToNonVariable { name } => {
                write!(f, "cannot assign to `{name}` because it is not a variable")
            }
            SemanticErrorKind::ReturnOutsideFunction => {
                write!(f, "`return` is only allowed inside a function")
            }
            SemanticErrorKind::OuterVariableInFunction { name } => write!(
                f,
                "variable `{name}` is declared outside this function and cannot be used here"
            ),
            SemanticErrorKind::NotCallable { name } => write!(f, "`{name}` is not a function"),
            SemanticErrorKind::WrongArgumentCount {
                name,
                expected,
                found,
            } => write!(
                f,
                "function `{name}` takes {expected} argument(s) but {found} were given"
            ),
        }
    }
}

impl fmt::Display for SemanticError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} at line {}, column {}",
            self.kind, self.span.start.line, self.span.start.column
        )
    }
}

impl std::error::Error for SemanticError {}