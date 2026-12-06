use crate::lexer::LexerError;
use crate::parser::{ParseError, ParseErrorKind};
use crate::semantic::SemanticError;
use crate::span::Span;

// One problem found in a program, ready to be shown to the user.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostic {
    // "error" for problems found before the program runs, "runtime error" afterwards.
    pub label: &'static str,
    pub message: String,
    pub span: Span,
}

impl Diagnostic {
    pub fn error(message: impl Into<String>, span: Span) -> Self {
        Self {
            label: "error",
            message: message.into(),
            span,
        }
    }

    pub fn runtime_error(message: impl Into<String>, span: Span) -> Self {
        Self {
            label: "runtime error",
            message: message.into(),
            span,
        }
    }
}

impl From<LexerError> for Diagnostic {
    fn from(error: LexerError) -> Self {
        Diagnostic::error(error.message(), error.span)
    }
}

impl From<ParseError> for Diagnostic {
    fn from(error: ParseError) -> Self {
        match error.kind {
            ParseErrorKind::Lexical(inner) => inner.into(),
            kind @ ParseErrorKind::TooManyErrors { .. } => Diagnostic {
                label: "note",
                message: kind.to_string(),
                span: error.span,
            },
            kind => Diagnostic::error(kind.to_string(), error.span),
        }
    }
}

impl From<SemanticError> for Diagnostic {
    fn from(error: SemanticError) -> Self {
        Diagnostic::error(error.kind.to_string(), error.span)
    }
}

// Formats a diagnostic with the source line it points at:
//
//   error: expected f32, found i32
//    --> main.mlg:3:15
//     |
//   3 | let x: f32 be 1
//     |               ^
pub fn render(file: &str, source: &str, diagnostic: &Diagnostic) -> String {
    let start = diagnostic.span.start;
    let end = diagnostic.span.end;
    let line_text = source.lines().nth(start.line - 1).unwrap_or("");
    let line_length = line_text.chars().count();

    // Columns count characters, starting at 1.
    let before = start.column.saturating_sub(1);
    let width = if end.line == start.line {
        end.column.saturating_sub(start.column)
    } else {
        // A span over several lines underlines the rest of its first line.
        line_length.saturating_sub(before)
    }
    .max(1);

    // Tabs are copied so the marker lines up with the source line.
    let padding: String = line_text
        .chars()
        .map(|ch| if ch == '\t' { '\t' } else { ' ' })
        .chain(std::iter::repeat(' '))
        .take(before)
        .collect();

    let number = start.line.to_string();
    let gutter = " ".repeat(number.len());

    format!(
        "{label}: {message}\n{gutter}--> {file}:{line}:{column}\n{gutter} |\n{number} | {text}\n{gutter} | {padding}{marker}\n",
        label = diagnostic.label,
        message = diagnostic.message,
        line = start.line,
        column = start.column,
        text = line_text,
        marker = "^".repeat(width),
    )
}