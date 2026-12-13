use std::fmt;

use crate::span::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum RuntimeErrorKind {
    IntegerOverflow,
    DivisionByZero,
    IndexOutOfBounds { index: i32, length: usize },
    StringTooLong { limit: usize }, // A String would grow past the limit.
    StackOverflow { limit: usize },
    EndOfInput, // `ask` when there is no more input
    UnwrapFailed { message: String }, // `unwrap` of a `none` or a `fail`, or `error_of` of an `ok`.
    ListTooLong { limit: usize }, // A List that would hold more elements than the limit.
    LengthMismatch { function: &'static str, first: usize, second: usize }, // `zip_with` on two lists of different lengths.
    NegativeCount { function: &'static str, count: i32 }, // `take` or `drop` with a negative count.
    EmptySeparator, // `split` with an empty separator.
    EmptySum,
    EmptySearch, // `count(text, "")`.
    InvalidSlice { start: i32, end: i32, length: usize }, // `slice(xs, start, end)` with bounds that do not fit the value.
    InputFailed { message: String },
    InvalidNumber { text: String, expected: &'static str }, 
    FileError { path: String, message: String }, // `read_file`, `write_file` or `append_file` failed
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
            RuntimeErrorKind::IndexOutOfBounds { index, length } => write!(f, "index {index} is out of bounds for an array of length {length}"),
            RuntimeErrorKind::StringTooLong { limit } => write!(f, "the string would be longer than {limit} bytes; is a loop making it grow forever?"),
            RuntimeErrorKind::LengthMismatch { function, first, second } => write!(f, "`{function}` needs two lists of the same length, but they have {first} and {second} elements"),
            RuntimeErrorKind::NegativeCount { function, count } => write!(f, "`{function}` needs a count of 0 or more, but got {count}"),
            RuntimeErrorKind::ListTooLong { limit } => write!(f, "a list would hold more than {limit} elements"),
            RuntimeErrorKind::InvalidSlice { start, end, length } => write!(f, "cannot slice from {start} to {end} a value of length {length}; it need 0 <= start <= end <= {length}"),
            RuntimeErrorKind::EmptySum => write!(f, "cannot take the `sum` of an empty list; check `length` first"),
            RuntimeErrorKind::EmptySearch => write!(f, "cannot count the occurrences of an empty String"),
            RuntimeErrorKind::EmptySeparator => write!(f, "`split` needs a separator that is not empty"),
            RuntimeErrorKind::UnwrapFailed { message } => write!(f, "`unwrap` failed: {message}"),
            RuntimeErrorKind::EndOfInput => write!(f, "`ask` found no more input to read"),
            RuntimeErrorKind::InputFailed { message } => write!(f, "could not read input: {message}"),
            RuntimeErrorKind::InvalidNumber { text, expected } => write!(f, "cannot read {text:?} as {expected}"),
            RuntimeErrorKind::FileError { path, message } => write!(f, "file `{path}`: {message}"),
            RuntimeErrorKind::StackOverflow { limit } => write!(f, "too many nested function calls (the limit is {limit}); is a function calling itself forever?"),
            RuntimeErrorKind::UninitializedName { name } => write!(f, "`{name}` is used before the statement that defines it has run"),
            RuntimeErrorKind::OutputFailed { message } => write!(f, "could not write output: {message}"),
            RuntimeErrorKind::Internal { message } => write!(f, "internal error: {message}")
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