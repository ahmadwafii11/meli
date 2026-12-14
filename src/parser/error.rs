use std::fmt;

use crate::lexer::{LexerError, TokenKind};
use crate::span::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum ParseErrorKind {
    // A lexical error found while scanning the source.
    Lexical(LexerError),
    UnexpectedToken { found: String, expected: String },
    UnexpectedIndent,
    MissingExpression { found: String },
    MissingColon { found: String },
    MissingBlock { found: String },
    MissingNewline { found: String },
    MissingClosingDelimiter { expected: &'static str, found: String },
    InvalidOperatorSequence { expected: &'static str, found: String },
    ChainedComparison,
    ChainedRange,
    InvalidTypeAnnotation { found: String },
    InvalidFunctionDeclaration { expected: &'static str, found: String },
    InvalidConditionalStructure { reason: &'static str },
    InvalidPattern { found: String },  // A `case` pattern that is not `some(x)`, `none`, `ok(x)`, `fail(x)` or `_`.
    EmptyMatch, // A `match` with no `case`.
    // MissingThen { found: String }, // `when c a otherwise b`: the condition of a `when` expression is not followed by `then`.
    // MissingOtherwise { found: String }, // `when c then a otherwise b`: the last `otherwise` is not followed by a block.
    MixedFieldArguments, // `Point(x: 1, 2)`: some arguments have a name and some do not.
    TupleNeedsTwoElements, // `(x,)` or `()`: a tuple has at least two elements.
    InvalidFieldName { found: String }, // `p.` followed by something other than a field name or a position.
    BlockLambdaNotAllowedHere, // `function(n):` with a block, somewhere other than the value of `let`, `var`, `set` or `return`.
    IntegerOutOfRange,
    FloatOutOfRange,
    InvalidInterpolation(&'static str), // Something other than one expression inside `{...}` of a format string.
    TooManyErrors { limit: usize }, // Added after the last reported error when more were found.
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParseError {
    pub kind: ParseErrorKind,
    pub span: Span,
}

impl ParseError {
    pub fn new(kind: ParseErrorKind, span: Span) -> Self {
        Self { kind, span }
    }
}

impl From<LexerError> for ParseError {
    fn from(error: LexerError) -> Self {
        let span = error.span;

        Self {
            kind: ParseErrorKind::Lexical(error),
            span,
        }
    }
}

// Describes a token kind for use in error messages.
pub fn describe_token_kind(kind: TokenKind) -> &'static str {
    use TokenKind::*;

    match kind {
        Let => "`let`",
        Var => "`var`",
        Set => "`set`",
        Define => "`define`",
        Function => "`function`",
        Struct => "`struct`",
        Returns => "`returns`",
        When => "`when`",
        Otherwise => "`otherwise`",
        Match => "`match`",
        Case => "`case`",
        Return => "`return`",
        Break => "`break`",
        Continue => "`continue`",
        Show => "`show`",
        Use => "`use`",
        Repeat => "`repeat`",
        For => "`for`",
        Each => "`each`",
        While => "`while`",
        In => "`in`",
        Be => "`be`",
        To => "`to`",
        As => "`as`",
        Is => "`is`",
        Equal => "`equal`",
        Greater => "`greater`",
        Less => "`less`",
        Than => "`than`",
        At => "`at`",
        Least => "`least`",
        Most => "`most`",
        And => "`and`",
        Or => "`or`",
        Not => "`not`",
        True => "`true`",
        False => "`false`",
        Identifier => "an identifier",
        IntegerLiteral => "an integer literal",
        FloatLiteral => "a float literal",
        StringLiteral => "a string literal",
        FormatString => "a format string",
        CharLiteral => "a character literal",
        Plus => "`+`",
        Minus => "`-`",
        Star => "`*`",
        Slash => "`/`",
        Percent => "`%`",
        MatrixMultiply => "`@`",
        EqualEqual => "`==`",
        NotEqual => "`!=`",
        GreaterThan => "`>`",
        LessThan => "`<`",
        GreaterEqual => "`>=`",
        LessEqual => "`<=`",
        Assign => "`=`",
        LeftParen => "`(`",
        RightParen => "`)`",
        LeftBracket => "`[`",
        RightBracket => "`]`",
        LeftBrace => "`{`",
        RightBrace => "`}`",
        Colon => "`:`",
        Comma => "`,`",
        Dot => "`.`",
        Range => "`..`",
        Arrow => "`->`",
        Newline => "end of line",
        Indent => "an indented block",
        Dedent => "end of block",
        Eof => "end of file",
    }
}

impl fmt::Display for ParseErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseErrorKind::Lexical(error) => write!(f, "{error}"),
            ParseErrorKind::UnexpectedToken { found, expected } => write!(f, "expected {expected}, found {found}"),
            ParseErrorKind::UnexpectedIndent => write!(f, "unexpected indentation"),
            //ParseErrorKind::MissingThen { found } =>  write!(f, "expected `then` after the condition, found {found}"),
            // ParseErrorKind::MissingOtherwise { found } => write!(f, "a `when` expression needs `otherwise` and a value for when the condition is false, found {found}"),
            ParseErrorKind::MissingExpression { found } => write!(f, "expected an expression, found {found}"),
            ParseErrorKind::MissingColon { found } => write!(f, "expected `:`, found {found}"),
            ParseErrorKind::MissingBlock { found } => write!(f, "expected an indented block on the next line, found {found}"),
            ParseErrorKind::MissingNewline { found } => write!(f, "expected end of line, found {found}"),
            ParseErrorKind::MissingClosingDelimiter { expected, found } => write!(f, "expected closing `{expected}`, found {found}"),
            ParseErrorKind::InvalidOperatorSequence { expected, found } => write!(f, "invalid comparison: expected {expected}, found {found}"),
            ParseErrorKind::ChainedComparison => write!(f, "comparisons cannot be chained; use `and` to combine them"),
            ParseErrorKind::ChainedRange => write!(f, "ranges cannot be chained"),
            ParseErrorKind::InvalidTypeAnnotation { found } => write!(f, "invalid type, found {found}"),
            ParseErrorKind::InvalidFunctionDeclaration { expected, found } => write!(f, "invalid function declaration: expected {expected}, found {found}"),
            ParseErrorKind::InvalidConditionalStructure { reason } => write!(f, "{reason}"),
            ParseErrorKind::InvalidPattern { found } => write!(f, "{found} is not a pattern; use `some(name)`, `none`, `ok(name)`, `fail(name)` or `_`"),
            ParseErrorKind::BlockLambdaNotAllowedHere => write!(f, "a function with a block body can only be the whole value of `let`, `var`, `set` or `return`; bind it to a variable first, or use `->` with one expression"),
            ParseErrorKind::MixedFieldArguments => write!(f, "give every field a name (`Point(x: 1, y: 2)`) or none of them (a function call)"),
            ParseErrorKind::TupleNeedsTwoElements => write!(f, "a tuple has at least two elements, such as `(1, \"a\")`"),
            ParseErrorKind::InvalidFieldName { found } => write!(f, "expected a field name or a position after `.`, found {found}"),
            ParseErrorKind::EmptyMatch => write!(f, "a `match` needs at least one `case`"),
            ParseErrorKind::IntegerOutOfRange => write!(f, "integer literal is out of range"),
            ParseErrorKind::FloatOutOfRange => write!(f, "float literal is out of range"),
            ParseErrorKind::InvalidInterpolation(reason) => write!(f, "invalid interpolation: {reason}"),
            ParseErrorKind::TooManyErrors { limit } => write!(f, "too many errors; only the first {limit} are shown"),
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            // The lexical error already carries its own position.
            ParseErrorKind::Lexical(error) => write!(f, "{error}"),
            kind => write!(f, "{kind} at line {}, column {}", self.span.start.line, self.span.start.column),
        }
    }
}

impl std::error::Error for ParseError {}