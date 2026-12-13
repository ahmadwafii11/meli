use std::collections::VecDeque;

use super::cursor::Cursor;
use super::{LexerError, LexerErrorKind};
use super::{Token, TokenKind};

use crate::span::{Position, Span};

// Converts MeliLang source code into a token stream
pub struct Lexer<'src> {
    cursor: Cursor<'src>,
    pending: VecDeque<Result<Token, LexerError>>,// Queued results returned before scanning anything new. Holds Indent, Dedent,the synthetic end-of-file Newline, and indentation errors, in source order.
    indentation_stack: Vec<usize>, // Open indentation levels; always starts with 0
    indent_char: Option<char>, // ' ' or '\t', fixed by the first indented line of the file
    at_line_start: bool, // True until the current line produces its first token
    eof_emitted: bool, // Makes Eof stable once it has been reached
}

impl<'src> Lexer<'src> {
    // Creates a new Lexer from source code
    pub fn new(source: &'src str) -> Self {
        Self {
            cursor: Cursor::new(source),
            pending: VecDeque::new(),
            indentation_stack: vec![0],
            indent_char: None,
            at_line_start: true,
            eof_emitted: false,
        }
    }

    // Returns the current source position
    pub fn position(&self) -> Position { self.cursor.position() }

    // Returns true if the source has been fully consumed
    pub fn is_at_end(&self) -> bool { self.cursor.is_at_end() }

    // True when no token or error is queued.
    fn pending_is_empty(&self) -> bool { self.pending.is_empty() }

    // Returns the current character without consuming it
    pub fn peek(&self) -> Option<char> { self.cursor.peek() }

    // Returns the next character without consuming it
    pub fn peek_next(&self) -> Option<char> { self.cursor.peek_next() }

    // Consumes and returns the current character
    pub fn advanced(&mut self) -> Option<char> { self.cursor.advanced() }

    // Produces the next token, or a lexical error
    pub fn next_token(&mut self) -> Result<Token, LexerError> {
        // Return queued tokens and errors first.
        if let Some(item) = self.pending.pop_front() {
            return item;
        }

        // EOF is stable after being emitted.
        if self.eof_emitted {
            return Ok(self.make_empty_token(TokenKind::Eof));
        }

        loop {
            // At the start of a line: skip blank and comment-only lines, then measure indentation and queue Indent, Dedent, or an error.
            if self.at_line_start {
                self.begin_line();

                if let Some(item) = self.pending.pop_front() {
                    return item;
                }
            }

            match self.cursor.peek() {
                // Whitespace between tokens (leading whitespace is handled by begin_line).
                Some(' ' | '\t') => {
                    self.cursor.advanced();
                }

                // End of a logical line. 
                // Only reached after at least one token on the line, because begin_line consumes blank lines silently.
                Some('\n' | '\r') => {
                    return Ok(self.scan_newline());
                }

                // Single-line comment.
                Some('#') => {
                    self.skip_comment();
                }

                // Identifier or reserved keyword.
                Some(ch) if ch.is_ascii_alphabetic() || ch == '_' => {
                    // `f"..."` is a format string; any other `f` starts an identifier.
                    if ch == 'f' && self.cursor.peek_next() == Some('"') {
                        return self.scan_format_string();
                    }

                    return Ok(self.scan_identifier());
                }

                // Numeric literal (integer, float, or scientific notation).
                Some(ch) if ch.is_ascii_digit() => {
                    return self.scan_number();
                }

                // String literal.
                Some('"') => {
                    return self.scan_quoted('"');
                }

                // Character literal.
                Some('\'') => {
                    return self.scan_quoted('\'');
                }

                // Operators and delimiters.
                Some(
                    '+' | '-' | '*' | '/' | '%' | '@' | '=' | '(' | ')' | '[' | ']' | '{' | '}'
                    | ':' | ',' | '.',
                ) => {
                    return Ok(self.scan_symbol());
                }

                // End of source.
                None => {
                    return Ok(self.finish_eof());
                }

                // Unsupported character in this implementation stage.
                Some(character) => {
                    let start = self.cursor.position();

                    self.cursor.advanced();

                    let end = self.cursor.position();

                    let span = Span::new(start, end);

                    return Err(LexerError::new(
                        LexerErrorKind::UnexpectedCharacter { character },
                        span,
                    ));
                }
            }
        }
    }

    fn make_token(&self, kind: TokenKind, start: Position, end: Position) -> Token {
        let lexeme = self.cursor.slice(start, end).unwrap_or("").to_string();

        Token {
            kind,
            lexeme,
            span: Span::new(start, end),
        }
    }

    fn make_empty_token(&self, kind: TokenKind) -> Token {
        let position = self.cursor.position();

        Token {
            kind,
            lexeme: String::new(),
            span: Span::empty(position),
        }
    }

    // Consumes one line break (`\n`, `\r`, or `\r\n`) without producing a token.
    fn consume_newline(&mut self) {
        match self.cursor.peek() {
            Some('\r') => {
                self.cursor.advanced();

                if self.cursor.peek() == Some('\n') {
                    self.cursor.advanced();
                }
            }

            Some('\n') => {
                self.cursor.advanced();
            }

            _ => unreachable!("Expected newline character"),
        }
    }

    // Scans the line break that ends a logical line and produces a Newline token.
    fn scan_newline(&mut self) -> Token {
        let start = self.cursor.position();

        self.consume_newline();

        let end = self.cursor.position();

        self.at_line_start = true;

        self.make_token(TokenKind::Newline, start, end)
    }

    // Handles the start of a physical line.
    //
    // Blank lines (only spaces and tabs) and comment-only lines are consumed
    // silently: they produce no Newline, Indent, or Dedent, and their
    // indentation is never checked. This repeats until a line with code or the
    // end of the source is reached. For a line with code, the leading
    // whitespace is consumed and measured by `start_content_line`.
    //
    // On return, either `at_line_start` is false (the cursor is on the first
    // token of a line with code and `pending` may hold Indent, Dedent, or an
    // error), or the end of the source was reached with `at_line_start` still true.
    fn begin_line(&mut self) {
        loop {
            let whitespace_start = self.cursor.position();

            while matches!(self.cursor.peek(), Some(' ' | '\t')) {
                self.cursor.advanced();
            }

            let whitespace_end = self.cursor.position();

            match self.cursor.peek() {
                // Whitespace-only last line.
                None => return,

                // Blank line.
                Some('\n' | '\r') => self.consume_newline(),

                // Comment-only line. The line break (or end of source) is handled
                // on the next iteration, which then sees an empty line.
                Some('#') => self.skip_comment(),

                // A line with code.
                Some(_) => {
                    self.start_content_line(whitespace_start, whitespace_end);
                    return;
                }
            }
        }
    }

    // Compares the indentation of a line with code to the open indentation levels.
    //
    //   deeper than the current level  -> push the level, queue Indent
    //   same as the current level      -> nothing
    //   shallower                      -> pop levels, queue one Dedent per level
    //
    // Errors are queued after the Dedent tokens that precede them:
    //   MixedIndentation    tabs and spaces are mixed on one line, or the line uses
    //                       the other character than the rest of the file.
    //
    //                       The line is then left at the current level.
    //   InvalidIndentation  the line returns to a level that was never opened.
    //                       The line stays at the nearest enclosing level.
    //
    // Whether an Indent is allowed here at all (it needs a block header before it) is decided by the Parser, not by the Lexer.
    fn start_content_line(&mut self, whitespace_start: Position, whitespace_end: Position) {
        self.at_line_start = false;

        // Indentation characters are ASCII, so bytes and characters coincide.
        let width = whitespace_end.offset - whitespace_start.offset;
        let span = Span::new(whitespace_start, whitespace_end);

        if width > 0 {
            let whitespace = self
                .cursor
                .slice(whitespace_start, whitespace_end)
                .unwrap_or("");
            let has_tab = whitespace.contains('\t');
            let has_space = whitespace.contains(' ');
            let line_char = if has_tab { '\t' } else { ' ' };

            let mixed = (has_tab && has_space)
                || self
                    .indent_char
                    .is_some_and(|established| established != line_char);

            if mixed {
                self.pending
                    .push_back(Err(LexerError::new(LexerErrorKind::MixedIndentation, span)));
                return;
            }

            if self.indent_char.is_none() {
                self.indent_char = Some(line_char);
            }
        }

        let current = *self
            .indentation_stack
            .last()
            .expect("the indentation stack always contains level 0");

        if width > current {
            self.indentation_stack.push(width);

            let indent = self.make_token(TokenKind::Indent, whitespace_start, whitespace_end);

            self.pending.push_back(Ok(indent));
        } else if width < current {
            while self
                .indentation_stack
                .last()
                .is_some_and(|&level| level > width)
            {
                self.indentation_stack.pop();

                let dedent = self.make_empty_token(TokenKind::Dedent);

                self.pending.push_back(Ok(dedent));
            }

            if self.indentation_stack.last() != Some(&width) {
                self.pending.push_back(Err(LexerError::new(
                    LexerErrorKind::InvalidIndentation,
                    span,
                )));
            }
        }
    }

    fn skip_comment(&mut self) {
        while let Some(ch) = self.cursor.peek() {
            if ch == '\n' || ch == '\r' {
                break;
            }

            self.cursor.advanced();
        }
    }

    fn scan_identifier(&mut self) -> Token {
        let start = self.cursor.position();

        self.cursor.advanced();

        while let Some(ch) = self.cursor.peek() {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                self.cursor.advanced();
            } else {
                break;
            }
        }

        let end = self.cursor.position();

        let lexeme = self.cursor.slice(start, end).unwrap_or("");

        let kind = Self::keyword_kind(lexeme).unwrap_or(TokenKind::Identifier);

        self.at_line_start = false;

        self.make_token(kind, start, end)
    }

    // Scans a numeric literal.
    //
    // Accepted forms:
    //   integer      100
    //   decimal      0.001
    //   scientific   1.5e-4, 1e5, 2E+3   (always a FloatLiteral)
    //
    // A `.` belongs to the number only when a digit follows it. `..` after digits is never consumed, so `0..100` lexes as 0, `..`, 100.
    // The sign is not part of the literal; `-` is a separate Minus token.
    fn scan_number(&mut self) -> Result<Token, LexerError> {
        let start = self.cursor.position();

        self.consume_digits();

        // `pair.0.1`: after a field dot a number is only an index, never a decimal.
        let before = self.cursor.text_before(start.offset, 2);

        if before.ends_with('.') && !before.ends_with("..") {
            let end = self.cursor.position();

            self.at_line_start = false;

            return Ok(self.make_token(TokenKind::IntegerLiteral, start, end));
        }

        let mut is_float = false;

        // Fractional part.
        if self.cursor.peek() == Some('.') {
            match self.cursor.peek_next() {
                Some(next) if next.is_ascii_digit() => {
                    self.cursor.advanced(); // '.'
                    self.consume_digits();
                    is_float = true;
                }

                // `..` is the range operator and ends the number here.
                Some('.') => {}

                // A decimal point must be followed by a digit (`1.` is invalid).
                _ => {
                    self.cursor.advanced(); // '.'
                    return Err(self.invalid_number(start));
                }
            }
        }

        // Exponent part.
        if matches!(self.cursor.peek(), Some('e' | 'E')) {
            self.cursor.advanced();

            if matches!(self.cursor.peek(), Some('+' | '-')) {
                self.cursor.advanced();
            }

            if !matches!(self.cursor.peek(), Some(ch) if ch.is_ascii_digit()) {
                return Err(self.invalid_number(start));
            }

            self.consume_digits();
            is_float = true;
        }

        // A number must not run into a letter, underscore, or second decimal point.
        let glued = match self.cursor.peek() {
            Some(ch) if ch.is_ascii_alphabetic() || ch == '_' => true,
            Some('.') => matches!(self.cursor.peek_next(), Some(next) if next.is_ascii_digit()),
            _ => false,
        };

        if glued {
            return Err(self.invalid_number(start));
        }

        let end = self.cursor.position();

        self.at_line_start = false;

        let kind = if is_float {
            TokenKind::FloatLiteral
        } else {
            TokenKind::IntegerLiteral
        };

        Ok(self.make_token(kind, start, end))
    }

    // Consumes zero or more ASCII digits.
    fn consume_digits(&mut self) {
        while matches!(self.cursor.peek(), Some(ch) if ch.is_ascii_digit()) {
            self.cursor.advanced();
        }
    }

    // Builds an InvalidNumber error for the literal that began at `start`.
    //
    // The rest of the malformed literal is consumed first so that the error span covers all of it and the next call to `next_token` does not report a second error for the same text (for example `1.2.3` or `123abc`).
    fn invalid_number(&mut self, start: Position) -> LexerError {
        while let Some(ch) = self.cursor.peek() {
            let continues = ch.is_ascii_alphanumeric()
                || ch == '_'
                || (ch == '.'
                    && matches!(self.cursor.peek_next(), Some(next) if next.is_ascii_digit()));

            if !continues {
                break;
            }

            self.cursor.advanced();
        }

        let end = self.cursor.position();

        self.at_line_start = false;

        LexerError::new(LexerErrorKind::InvalidNumber, Span::new(start, end))
    }

    // Scans a string literal (`"..."`) or a character literal (`'...'`).
    //
    // Both are single-line and share the same escape sequences:
    //   \n  \t  \r  \\  \"  \'  \0
    //
    // The token lexeme is the original source text, including the quotes and without decoding escapes. 
    // Decoding is done later, when the Parser builds the AST literal.
    //
    // Errors (the earliest one in the source is reported):
    //   InvalidEscapeSequence    unsupported escape, such as `\x`
    //   UnterminatedString       no closing `"` before the end of the line
    //   UnterminatedCharacter    no closing `'` before the end of the line
    //   InvalidCharacterLiteral  closed, but not exactly one character (`''`, `'AB'`)
    //
    // Whatever the error, the rest of the literal up to its closing quote (or the end of the line) is consumed first, so one malformed literal produces exactly one error and the Lexer can continue with the next token.
    fn scan_quoted(&mut self, quote: char) -> Result<Token, LexerError> {
        let start = self.cursor.position();
        let is_char = quote == '\'';

        self.cursor.advanced(); // opening quote

        let mut character_count = 0usize; // an escape sequence counts as one character
        let mut first_error: Option<LexerError> = None;
        let mut terminated = false;

        loop {
            match self.cursor.peek() {
                // A literal cannot span lines.
                None | Some('\n' | '\r') => break,

                Some(ch) if ch == quote => {
                    self.cursor.advanced();
                    terminated = true;
                    break;
                }

                Some('\\') => {
                    let escape_start = self.cursor.position();

                    self.cursor.advanced(); // backslash

                    // A backslash at the end of the line leaves the literal unterminated.
                    let Some(escaped) = self.cursor.peek() else {
                        break;
                    };

                    if escaped == '\n' || escaped == '\r' {
                        break;
                    }

                    self.cursor.advanced();
                    character_count += 1;

                    if !Self::is_valid_escape(escaped) && first_error.is_none() {
                        let escape_end = self.cursor.position();
                        let sequence = self
                            .cursor
                            .slice(escape_start, escape_end)
                            .unwrap_or("")
                            .to_string();

                        first_error = Some(LexerError::new(
                            LexerErrorKind::InvalidEscapeSequence { sequence },
                            Span::new(escape_start, escape_end),
                        ));
                    }
                }

                Some(_) => {
                    self.cursor.advanced();
                    character_count += 1;
                }
            }
        }

        let end = self.cursor.position();

        self.at_line_start = false;

        if let Some(error) = first_error {
            return Err(error);
        }

        let span = Span::new(start, end);

        if !terminated {
            let kind = if is_char {
                LexerErrorKind::UnterminatedCharacter
            } else {
                LexerErrorKind::UnterminatedString
            };

            return Err(LexerError::new(kind, span));
        }

        if is_char && character_count != 1 {
            return Err(LexerError::new(
                LexerErrorKind::InvalidCharacterLiteral,
                span,
            ));
        }

        let kind = if is_char {
            TokenKind::CharLiteral
        } else {
            TokenKind::StringLiteral
        };

        Ok(self.make_token(kind, start, end))
    }

    // Scans `f"text {expression} text"`. 
    // Inside the quotes, `{{` and `}}` stand for one brace each, `{expression}` holds an expression, and escapes work as in an ordinary string. 
    // The expression is not scanned here: the parser reads it from the lexeme. 
    // This only finds where it starts and ends and rejects what the parser could not read back (a quote, a nested brace, or a comment).
    // As in `scan_quoted`, the whole literal is consumed even after an error, so one malformed literal gives one error and scanning goes on after it.
    fn scan_format_string(&mut self) -> Result<Token, LexerError> {
        use LexerErrorKind::{InvalidEscapeSequence, InvalidInterpolation};

        let start = self.cursor.position();

        self.cursor.advanced(); // f
        self.cursor.advanced(); // opening quote

        let mut first_error: Option<LexerError> = None;
        let mut terminated = false;

        // The start of the expression being read, or None outside braces.
        let mut open_brace: Option<(Position, bool)> = None; // (position, has any content)

        loop {
            let here = self.cursor.position();

            let Some(ch) = self.cursor.peek() else { break };

            if ch == '\n' || ch == '\r' {
                break;
            }

            let note = |error: LexerError, slot: &mut Option<LexerError>| {
                if slot.is_none() {
                    *slot = Some(error);
                }
            };

            match (open_brace, ch) {
                (None, '"') => {
                    self.cursor.advanced();
                    terminated = true;

                    break;
                }
                (Some(_), '"') => {
                    note(
                        LexerError::new(
                            InvalidInterpolation("a string cannot be written inside {...}"),
                            Span::new(here, self.cursor.position()),
                        ),
                        &mut first_error,
                    );
                    self.cursor.advanced();
                    terminated = true;

                    break;
                }
                (None, '{') => {
                    self.cursor.advanced();

                    if self.cursor.peek() == Some('{') {
                        self.cursor.advanced(); // {{ is one literal brace
                    } else {
                        open_brace = Some((here, false));
                    }
                }
                (None, '}') => {
                    self.cursor.advanced();

                    if self.cursor.peek() == Some('}') {
                        self.cursor.advanced(); // }} is one literal brace
                    } else {
                        note(
                            LexerError::new(
                                InvalidInterpolation("a lone `}` must be written as `}}`"),
                                Span::new(here, self.cursor.position()),
                            ),
                            &mut first_error,
                        );
                    }
                }
                (Some((opened, has_content)), '}') => {
                    self.cursor.advanced();

                    if !has_content {
                        note(
                            LexerError::new(
                                InvalidInterpolation("`{}` needs an expression"),
                                Span::new(opened, self.cursor.position()),
                            ),
                            &mut first_error,
                        );
                    }

                    open_brace = None;
                }
                (Some(_), '{') => {
                    note(
                        LexerError::new(
                            InvalidInterpolation("braces cannot be nested inside {...}"),
                            Span::new(here, here),
                        ),
                        &mut first_error,
                    );
                    self.cursor.advanced();
                }
                (Some((opened, has_content)), other) => {
                    if other == '#' {
                        note(
                            LexerError::new(
                                InvalidInterpolation("a comment cannot start inside {...}"),
                                Span::new(here, here),
                            ),
                            &mut first_error,
                        );
                    }

                    self.cursor.advanced();
                    open_brace = Some((opened, has_content || !other.is_whitespace()));
                }
                (None, '\\') => {
                    let escape_start = here;

                    self.cursor.advanced(); // backslash

                    let Some(escaped) = self.cursor.peek() else {
                        break;
                    };

                    if escaped == '\n' || escaped == '\r' {
                        break;
                    }

                    self.cursor.advanced();

                    if !Self::is_valid_escape(escaped) {
                        let sequence = self
                            .cursor
                            .slice(escape_start, self.cursor.position())
                            .unwrap_or("")
                            .to_string();

                        note(
                            LexerError::new(
                                InvalidEscapeSequence { sequence },
                                Span::new(escape_start, self.cursor.position()),
                            ),
                            &mut first_error,
                        );
                    }
                }
                (None, _) => {
                    self.cursor.advanced();
                }
            }
        }

        let end = self.cursor.position();

        self.at_line_start = false;

        let span = Span::new(start, end);

        // An unterminated literal is the more useful report, even after another error.
        if !terminated {
            return Err(LexerError::new(LexerErrorKind::UnterminatedString, span));
        }

        if open_brace.is_some() && first_error.is_none() {
            first_error = Some(LexerError::new(
                InvalidInterpolation("`{` is never closed"),
                span,
            ));
        }

        if let Some(error) = first_error {
            return Err(error);
        }

        Ok(self.make_token(TokenKind::FormatString, start, end))
    }

    // Returns true for the character that may follow a backslash.
    fn is_valid_escape(ch: char) -> bool {
        matches!(ch, 'n' | 't' | 'r' | '\\' | '"' | '\'' | '0')
    }

    // Scans an operator or delimiter.
    // Multi-character symbols (`->` and `..`) are recognized before their shorter prefixes (`-` and `.`), following lexical rule 6 of the Token Specification.
    fn scan_symbol(&mut self) -> Token {
        let start = self.cursor.position();

        let first = self
            .cursor
            .advanced()
            .expect("scan_symbol requires a current character");

        let kind = match first {
            '+' => TokenKind::Plus,
            '-' => {
                if self.cursor.peek() == Some('>') {
                    self.cursor.advanced();
                    TokenKind::Arrow
                } else {
                    TokenKind::Minus
                }
            }
            '*' => TokenKind::Star,
            '/' => TokenKind::Slash,
            '%' => TokenKind::Percent,
            '@' => TokenKind::MatrixMultiply,
            '=' => TokenKind::Assign,
            '(' => TokenKind::LeftParen,
            ')' => TokenKind::RightParen,
            '[' => TokenKind::LeftBracket,
            ']' => TokenKind::RightBracket,
            '{' => TokenKind::LeftBrace,
            '}' => TokenKind::RightBrace,
            ':' => TokenKind::Colon,
            ',' => TokenKind::Comma,
            '.' => {
                if self.cursor.peek() == Some('.') {
                    self.cursor.advanced();
                    TokenKind::Range
                } else {
                    TokenKind::Dot
                }
            }
            _ => unreachable!("scan_symbol called on a non-symbol character"),
        };

        let end = self.cursor.position();

        self.at_line_start = false;

        self.make_token(kind, start, end)
    }

    fn keyword_kind(keyword: &str) -> Option<TokenKind> {
        Some(match keyword {
            "let" => TokenKind::Let,
            "var" => TokenKind::Var,
            "set" => TokenKind::Set,
            "define" => TokenKind::Define,
            "function" => TokenKind::Function,
            "struct" => TokenKind::Struct,
            "returns" => TokenKind::Returns,
            "when" => TokenKind::When,
            "otherwise" => TokenKind::Otherwise,
            "match" => TokenKind::Match,
            "case" => TokenKind::Case,
            "return" => TokenKind::Return,
            "break" => TokenKind::Break,
            "continue" => TokenKind::Continue,
            "show" => TokenKind::Show,
            "use" => TokenKind::Use,
            "repeat" => TokenKind::Repeat,
            "for" => TokenKind::For,
            "each" => TokenKind::Each,
            "while" => TokenKind::While,
            "in" => TokenKind::In,
            "be" => TokenKind::Be,
            "to" => TokenKind::To,
            "as" => TokenKind::As,

            "is" => TokenKind::Is,
            "equal" => TokenKind::Equal,
            "greater" => TokenKind::Greater,
            "less" => TokenKind::Less,
            "than" => TokenKind::Than,
            "at" => TokenKind::At,
            "least" => TokenKind::Least,
            "most" => TokenKind::Most,

            "and" => TokenKind::And,
            "or" => TokenKind::Or,
            "not" => TokenKind::Not,

            "true" => TokenKind::True,
            "false" => TokenKind::False,

            _ => return None,
        })
    }

    // Ends the token stream.
    // If the last line has code but no line break, a synthetic Newline (empty lexeme, empty span at the end of the source) closes that logical line.
    // Then one Dedent is produced for every indentation level still open, and finally Eof. 
    // Eof keeps being returned on later calls.
    fn finish_eof(&mut self) -> Token {
        if !self.at_line_start {
            self.at_line_start = true;

            let newline = self.make_empty_token(TokenKind::Newline);

            self.pending.push_back(Ok(newline));
        }

        while self.indentation_stack.len() > 1 {
            self.indentation_stack.pop();

            let dedent = self.make_empty_token(TokenKind::Dedent);

            self.pending.push_back(Ok(dedent));
        }

        self.eof_emitted = true;

        match self.pending.pop_front() {
            Some(Ok(token)) => token,
            _ => self.make_empty_token(TokenKind::Eof),
        }
    }
}

// Scans the whole source without stopping at errors. 
// Every lexical error is collected, and the offending text is skipped, so the tokens around it are still produced. 
// The token list always ends with an Eof token.
pub fn tokenize_recovering(source: &str) -> (Vec<Token>, Vec<LexerError>) {
    let mut lexer = Lexer::new(source);
    let mut tokens = Vec::new();
    let mut errors = Vec::new();

    loop {
        let before = lexer.position().offset;

        match lexer.next_token() {
            Ok(token) => {
                let is_eof = token.kind == TokenKind::Eof;

                tokens.push(token);

                if is_eof {
                    return (tokens, errors);
                }
            }
            Err(error) => {
                errors.push(error);

                // Every error consumes the bad text, but make sure of progress anyway.
                if lexer.position().offset == before && lexer.pending_is_empty() {
                    lexer.advanced();
                }
            }
        }
    }
}

// Scans the whole source. 
// The result always ends with an Eof token. 
// The first lexical error stops scanning and is returned.
pub fn tokenize(source: &str) -> Result<Vec<Token>, LexerError> {
    let mut lexer = Lexer::new(source);
    let mut tokens = Vec::new();

    loop {
        let token = lexer.next_token()?;
        let is_eof = token.kind == TokenKind::Eof;

        tokens.push(token);

        if is_eof {
            return Ok(tokens);
        }
    }
}