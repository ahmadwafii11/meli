mod error;
mod expression;
mod interpolation;
mod literal;
mod statement;
mod types;

pub use error::{describe_token_kind, ParseError, ParseErrorKind};

use crate::ast::Program;
use crate::lexer::{tokenize, tokenize_recovering, Token, TokenKind};
use crate::span::{Position, Span};

// Scans and parses a whole source text. Only the first error is reported.
pub fn parse(source: &str) -> Result<Program, ParseError> {
    let tokens = tokenize(source)?;

    parse_tokens(tokens)
}

// The most syntax errors reported for one source text.
pub const MAX_ERRORS: usize = 20;

pub fn parse_recovering(source: &str) -> (Program, Vec<ParseError>) {
    let (tokens, lexical) = tokenize_recovering(source);
    let end = tokens.last().map(|token| token.span.end).unwrap_or(START);

    let mut parser = Parser::new(tokens);
    parser.recovering = true;

    let program = parser.parse_program_recovering();
    let stopped = parser.stopped;

    // A line with a lexical error is already known to be broken; a syntax error
    // that only follows from the missing token would be noise.
    let lexical_lines: Vec<_> = lexical.iter().map(|error| error.span.start.line).collect();

    let mut errors: Vec<ParseError> = lexical.into_iter().map(ParseError::from).collect();

    errors.extend(
        parser
            .errors
            .into_iter()
            .filter(|error| !lexical_lines.contains(&error.span.start.line)),
    );
    errors.sort_by_key(|error| error.span.start.offset);

    if errors.len() > MAX_ERRORS || stopped {
        errors.truncate(MAX_ERRORS);
        errors.push(ParseError::new(
            ParseErrorKind::TooManyErrors { limit: MAX_ERRORS },
            Span::empty(end),
        ));
    }

    (program, errors)
}

pub fn parse_tokens(tokens: Vec<Token>) -> Result<Program, ParseError> {
    Parser::new(tokens).parse_program()
}

pub struct Parser {
    tokens: Vec<Token>,
    current: usize,
    // End of the last real (non-structural) token consumed.
    last_end: Position,
    // Error recovery (see `parse_recovering`). Off for `parse`, which stops at the first error.
    recovering: bool,
    errors: Vec<ParseError>,
    // Set when the error limit was reached and parsing was cut short.
    stopped: bool,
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
            recovering: false,
            errors: Vec::new(),
            stopped: false,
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

    // The statements of a program, skipping broken ones.
    fn parse_program_recovering(&mut self) -> Program {
        let mut statements = Vec::new();

        loop {
            // A Dedent here only follows an indentation error that was reported already.
            while matches!(self.peek_kind(), TokenKind::Newline | TokenKind::Dedent) {
                self.advance();
            }

            if self.check(TokenKind::Eof) {
                break;
            }

            let before = self.current;

            match self.parse_statement() {
                Ok(statement) => statements.push(statement),
                Err(error) => {
                    self.recover(error);

                    if self.current == before {
                        self.advance();
                    }
                }
            }
        }

        let span = match (statements.first(), statements.last()) {
            (Some(first), Some(last)) => Span::new(first.span().start, last.span().end),
            _ => Span::empty(START),
        };

        Program { statements, span }
    }

    // ---- error recovery ----

    // Records an error and moves to the start of the next statement.
    fn recover(&mut self, error: ParseError) {
        // `MissingBlock` at the first token of a line means the header was complete
        // and that line is a good statement; every other error leaves junk to skip.
        let skip_line =
            !(self.first_on_line() && matches!(error.kind, ParseErrorKind::MissingBlock { .. }));

        // A second error on the same line is almost always caused by the first.
        let same_line = self
            .errors
            .last()
            .is_some_and(|last| last.span.start.line == error.span.start.line);

        if !same_line {
            self.errors.push(error);
        }

        // One more than the limit shows that there is something left to report.
        if self.errors.len() > MAX_ERRORS {
            self.stopped = true;
            self.current = self.tokens.len() - 1; // the Eof token

            return;
        }

        self.synchronize(skip_line);
    }

    fn first_on_line(&self) -> bool {
        self.current == 0
            || matches!(
                self.tokens[self.current - 1].kind,
                TokenKind::Newline | TokenKind::Indent | TokenKind::Dedent
            )
    }

    // Skips the rest of the broken line and any indented block that belongs to it.
    fn synchronize(&mut self, skip_line: bool) {
        // An indent that no header asked for: the whole block is garbage.
        if self.check(TokenKind::Indent) {
            self.skip_block();

            return;
        }

        if skip_line {
            while !matches!(
                self.peek_kind(),
                TokenKind::Newline | TokenKind::Eof | TokenKind::Dedent | TokenKind::Indent
            ) {
                self.advance();
            }

            self.eat(TokenKind::Newline);
        }

        if self.check(TokenKind::Indent) {
            self.skip_block();
        }
    }

    // Skips an indented block, nested blocks included. Expects the current token to be Indent.
    fn skip_block(&mut self) {
        let mut depth = 0;

        loop {
            match self.peek_kind() {
                TokenKind::Eof => return,
                TokenKind::Indent => depth += 1,
                TokenKind::Dedent => {
                    depth -= 1;

                    if depth == 0 {
                        self.advance();

                        return;
                    }
                }
                _ => {}
            }

            self.advance();
        }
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