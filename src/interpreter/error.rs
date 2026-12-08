use std::fmt;

use crate::span::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum RuntimeErrorKind {
    IntegerOverflow,
    DivisionByZero,
    IndexOutOfBounds { index: i32, length: usize },
    StringTooLong { limit: usize }, // A String would grow past the limit.
    StackOverflow { limit: usize },
    UninitializedName { name: String }, // A name was used before the statement that defines it has run.
    OutputFailed { message: String },
    Internal { message: &'static str }, // Something the type checker should have rejected. Reaching it means a bug in meli.
}

#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeError {
    pub kind: RuntimeErrorKind,
    pub span: Span,
}

impl RuntimeError {
    pub fn new(kind: RuntimeErrorKind, span: Span) -> Self {
        Self { kind, span }
    }
}

impl fmt::Display for RuntimeErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RuntimeErrorKind::IntegerOverflow => write!(f, "integer overflow"),
            RuntimeErrorKind::DivisionByZero => write!(f, "division by zero"),
            RuntimeErrorKind::IndexOutOfBounds { index, length } => write!(
                f,
                "index {index} is out of bounds for an array of length {length}"
            ),
            RuntimeErrorKind::StringTooLong { limit } => write!(
                f,
                "the string would be longer than {limit} bytes; is a loop making it grow forever?"
            ),
            RuntimeErrorKind::StackOverflow { limit } => write!(
                f,
                "too many nested function calls (the limit is {limit}); is a function calling itself forever?"
            ),
            RuntimeErrorKind::UninitializedName { name } => {
                write!(f, "`{name}` is used before the statement that defines it has run")
            }
            RuntimeErrorKind::OutputFailed { message } => {
                write!(f, "could not write output: {message}")
            }
            RuntimeErrorKind::Internal { message } => {
                write!(f, "internal error: {message}")
            }
        }
    }
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} at line {}, column {}",
            self.kind, self.span.start.line, self.span.start.column
        )
    }
}

impl std::error::Error for RuntimeError {}