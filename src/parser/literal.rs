use super::{ParseError, ParseErrorKind, Parser};
use crate::ast::{Literal, LiteralExpression};
use crate::lexer::{Token, TokenKind};

impl Parser {
    // Converts a literal token into a literal value.
    // The Lexer keeps lexemes raw; numbers and escapes are decoded here.
    pub(super) fn literal_from_token(
        &self,
        token: &Token,
    ) -> Result<LiteralExpression, ParseError> {
        let out_of_range = |kind| ParseError::new(kind, token.span);

        let value = match token.kind {
            TokenKind::IntegerLiteral => Literal::Integer(
                token
                    .lexeme
                    .parse::<i64>()
                    .map_err(|_| out_of_range(ParseErrorKind::IntegerOutOfRange))?,
            ),
            TokenKind::FloatLiteral => {
                let number = token
                    .lexeme
                    .parse::<f64>()
                    .map_err(|_| out_of_range(ParseErrorKind::FloatOutOfRange))?;

                if !number.is_finite() {
                    return Err(out_of_range(ParseErrorKind::FloatOutOfRange));
                }

                Literal::Float(number)
            }
            TokenKind::True => Literal::Boolean(true),
            TokenKind::False => Literal::Boolean(false),
            TokenKind::StringLiteral => Literal::String(decode_quoted(&token.lexeme)),
            TokenKind::CharLiteral => {
                let decoded = decode_quoted(&token.lexeme);

                // The Lexer guarantees exactly one character.
                Literal::Char(decoded.chars().next().unwrap_or('\0'))
            }
            _ => unreachable!("not a literal token"),
        };

        Ok(LiteralExpression {
            value,
            span: token.span,
        })
    }
}

// Removes the surrounding quotes and decodes escape sequences.
// The Lexer has already rejected invalid escapes.
fn decode_quoted(lexeme: &str) -> String {
    let inner = &lexeme[1..lexeme.len() - 1];
    let mut output = String::with_capacity(inner.len());
    let mut chars = inner.chars();

    while let Some(ch) = chars.next() {
        if ch != '\\' {
            output.push(ch);
            continue;
        }

        match chars.next() {
            Some('n') => output.push('\n'),
            Some('t') => output.push('\t'),
            Some('r') => output.push('\r'),
            Some('0') => output.push('\0'),
            Some(other) => output.push(other), // \\ \" \'
            None => {}
        }
    }

    output
}