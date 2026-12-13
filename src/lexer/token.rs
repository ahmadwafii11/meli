use crate::span::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TokenKind {
    // Declaration and control-flow keywords
    Let,
    Var,
    Set,
    Define,
    Function,
    Struct,
    Returns,
    When,
    Otherwise,
    Match,
    Case,
    Return,
    Break,
    Continue,
    Show,
    Use,
    Repeat,
    For,
    Each,
    While,
    In,
    Be,
    To,
    As,

    // Comparison keywords
    Is,
    Equal,
    Greater,
    Less,
    Than,
    At,
    Least,
    Most,

    // Logical keywords
    And,
    Or,
    Not,

    // Boolean literals
    True,
    False,

    // Identifiers and literals
    Identifier,
    IntegerLiteral,
    FloatLiteral,
    StringLiteral,
    
    // `f"Hello, {name}"`: a string with expressions in braces.
    FormatString,
    CharLiteral,

    // Arithmetic operators
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    MatrixMultiply,

    // Comparison operators
    // Reserved for parsed / AST representation
    // The Lexer emits individual comparison keywords tokens
    EqualEqual,
    NotEqual,
    GreaterThan,
    LessThan,
    GreaterEqual,
    LessEqual,

    // Asignment
    Assign,

    // Delimiters
    LeftParen,
    RightParen,
    LeftBracket,
    RightBracket,
    LeftBrace,
    RightBrace,
    Colon,
    Comma,
    Dot,
    Range,
    Arrow,

    // Structural tokens
    Newline,
    Indent,
    Dedent,
    Eof,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub lexeme: String,
    pub span: Span,
}