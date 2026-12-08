use super::{ParseError, ParseErrorKind, Parser};
use crate::ast::{Expression, InterpolatedString, StringPart};
use crate::lexer::{tokenize, LexerError, Token, TokenKind};
use crate::span::{Position, Span};

impl Parser {
    // Turns `f"Hello, {name}!"` into text parts and expression parts.
    // The Lexer has already checked the shape of the literal: every `{` has a matching `}`, there is no quote or nested brace inside, and escapes are valid.
    // What is left is to decode the text and to parse each expression.
    pub(super) fn parse_format_string(&self, token: &Token) -> Result<Expression, ParseError> {
        let lexeme = token.lexeme.as_str();
        let body_start = 2; // Skip `f"` and stop before the closing quote.
        let body_end = lexeme.len() - 1;

        let mut parts = Vec::new();
        let mut text = String::new();
        let mut chars = lexeme[body_start..body_end].char_indices().peekable();

        while let Some((index, ch)) = chars.next() {
            let at = body_start + index;

            match ch {
                '\\' => match chars.next() {
                    Some((_, 'n')) => text.push('\n'),
                    Some((_, 't')) => text.push('\t'),
                    Some((_, 'r')) => text.push('\r'),
                    Some((_, '0')) => text.push('\0'),
                    Some((_, other)) => text.push(other),
                    None => {}
                },
                '{' if matches!(chars.peek(), Some((_, '{'))) => {
                    chars.next();
                    text.push('{');
                }
                '}' if matches!(chars.peek(), Some((_, '}'))) => {
                    chars.next();
                    text.push('}');
                }
                '{' => {
                    let from = at + 1;
                    let to = from
                        + lexeme[from..body_end]
                            .find('}')
                            .expect("the Lexer checked that the brace is closed");

                    // Move past the expression and its closing brace.
                    while let Some((next, _)) = chars.peek() {
                        if body_start + next > to {
                            break;
                        }

                        chars.next();
                    }

                    if !text.is_empty() {
                        parts.push(StringPart::Text(std::mem::take(&mut text)));
                    }

                    let expression =
                        self.parse_embedded(&lexeme[from..to], token.span.start, &lexeme[..from])?;

                    parts.push(StringPart::Expression(expression));
                }
                other => text.push(other),
            }
        }

        if !text.is_empty() {
            parts.push(StringPart::Text(text));
        }

        Ok(Expression::Interpolated(InterpolatedString {
            parts,
            span: token.span,
        }))
    }

    // Parses the source text between a pair of braces. 
    // `before` is the part of the literal in front of that text (starting with `f"`), so every token, and so every error, points at the right place in the real file.
    fn parse_embedded(
        &self,
        source: &str,
        literal_start: Position,
        before: &str,
    ) -> Result<Expression, ParseError> {
        // Leading blanks would be read as indentation.
        let blanks = source.len() - source.trim_start().len();
        let trimmed = source.trim();

        // Everything in a format string is on one line, so only the column moves.
        let origin = Position {
            offset: literal_start.offset + before.len() + blanks,
            line: literal_start.line,
            column: literal_start.column
                + before.chars().count()
                + source[..blanks].chars().count(),
        };

        let move_to_file = |position: Position| Position {
            offset: origin.offset + position.offset,
            line: origin.line + position.line - 1,
            column: if position.line == 1 {
                origin.column + position.column - 1
            } else {
                position.column
            },
        };

        let move_span = |span: Span| Span::new(move_to_file(span.start), move_to_file(span.end));

        let mut tokens = tokenize(trimmed).map_err(|error| {
            ParseError::from(LexerError::new(error.kind, move_span(error.span)))
        })?;

        for token in &mut tokens {
            token.span = move_span(token.span);
        }

        let mut parser = Parser::new(tokens);
        let expression = parser.parse_expression()?;

        if !matches!(parser.peek_kind(), TokenKind::Newline | TokenKind::Eof) {
            return Err(ParseError::new(
                ParseErrorKind::InvalidInterpolation("`{...}` must hold exactly one expression"),
                parser.peek().span,
            ));
        }

        Ok(expression)
    }
}