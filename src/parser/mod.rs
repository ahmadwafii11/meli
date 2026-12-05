mod error;
mod expression;
mod literal;
mod statement;
mod types;

pub use error::{describe_token_kind, ParseError, ParseErrorKind};

use crate::ast::Program;
use crate::lexer::{tokenize, Token, TokenKind};
use crate::span::{Position, Span};

// Scans and parses a whole source text. Only the first error is reported.
pub fn parse(source: &str) -> Result<Program, ParseError> {
    let tokens = tokenize(source)?;

    parse_tokens(tokens)
}

pub fn parse_tokens(tokens: Vec<Token>) -> Result<Program, ParseError> {
    Parser::new(tokens).parse_program()
}

pub struct Parser {
    tokens: Vec<Token>,
    current: usize,
    // End of the last real (non-structural) token consumed.
    last_end: Position,
}

const START: Position = Position {
    offset: 0,
    line: 1,
    column: 1,
};

impl Parser {
    pub fn new(mut tokens: Vec<Token>) -> Self {
        if tokens.last().map(|token| token.kind) != Some(TokenKind::Eof) {
            let at = tokens.last().map(|token| token.span.end).unwrap_or(START);

            tokens.push(Token {
                kind: TokenKind::Eof,
                lexeme: String::new(),
                span: Span::empty(at),
            });
        }

        let last_end = tokens[0].span.start;

        Self {
            tokens,
            current: 0,
            last_end,
        }
    }

    pub fn parse_program(&mut self) -> Result<Program, ParseError> {
        let mut statements = Vec::new();

        self.skip_newlines();

        while !self.check(TokenKind::Eof) {
            statements.push(self.parse_statement()?);
            self.skip_newlines();
        }

        let span = match (statements.first(), statements.last()) {
            (Some(first), Some(last)) => Span::new(first.span().start, last.span().end),
            _ => Span::empty(START),
        };

        Ok(Program { statements, span })
    }

    // ---- token helpers ----

    fn peek(&self) -> &Token {
        &self.tokens[self.current]
    }

    fn peek_kind(&self) -> TokenKind {
        self.peek().kind
    }

    // Looks `n` tokens ahead, stopping at Eof.
    fn peek_kind_at(&self, n: usize) -> TokenKind {
        let index = (self.current + n).min(self.tokens.len() - 1);

        self.tokens[index].kind
    }

    fn check(&self, kind: TokenKind) -> bool {
        self.peek_kind() == kind
    }

    fn advance(&mut self) -> Token {
        let token = self.tokens[self.current].clone();

        if token.kind != TokenKind::Eof {
            self.current += 1;
        }

        if !matches!(
            token.kind,
            TokenKind::Newline | TokenKind::Indent | TokenKind::Dedent | TokenKind::Eof
        ) {
            self.last_end = token.span.end;
        }

        token
    }

    fn eat(&mut self, kind: TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn skip_newlines(&mut self) {
        while self.check(TokenKind::Newline) {
            self.advance();
        }
    }

    fn start_position(&self) -> Position {
        self.peek().span.start
    }

    fn span_from(&self, start: Position) -> Span {
        Span::new(start, self.last_end)
    }

    // ---- error helpers ----

    fn error_here(&self, kind: ParseErrorKind) -> ParseError {
        ParseError::new(kind, self.peek().span)
    }

    fn found(&self) -> String {
        describe_token_kind(self.peek_kind()).to_string()
    }

    fn unexpected(&self, expected: &str) -> ParseError {
        self.error_here(ParseErrorKind::UnexpectedToken {
            found: self.found(),
            expected: expected.to_string(),
        })
    }

    fn expect(&mut self, kind: TokenKind, expected: &str) -> Result<Token, ParseError> {
        if self.check(kind) {
            Ok(self.advance())
        } else {
            Err(self.unexpected(expected))
        }
    }

    fn expect_colon(&mut self) -> Result<(), ParseError> {
        if self.eat(TokenKind::Colon) {
            Ok(())
        } else {
            Err(self.error_here(ParseErrorKind::MissingColon {
                found: self.found(),
            }))
        }
    }

    // A simple statement ends at a line break (or the end of the token stream).
    fn expect_newline(&mut self) -> Result<(), ParseError> {
        match self.peek_kind() {
            TokenKind::Newline => {
                self.advance();
                Ok(())
            }
            TokenKind::Eof => Ok(()),
            _ => Err(self.error_here(ParseErrorKind::MissingNewline {
                found: self.found(),
            })),
        }
    }

    fn expect_closing(&mut self, kind: TokenKind, symbol: &'static str) -> Result<(), ParseError> {
        if self.eat(kind) {
            Ok(())
        } else {
            Err(self.error_here(ParseErrorKind::MissingClosingDelimiter {
                expected: symbol,
                found: self.found(),
            }))
        }
    }
}