use super::{ParseError, ParseErrorKind, Parser};
use crate::ast::{GenericType, NamedType, TypeArgument, TypeExpression};
use crate::lexer::TokenKind;

impl Parser {
    // type = identifier [ "[" type_argument { "," type_argument } "]" ]
    pub(super) fn parse_type(&mut self) -> Result<TypeExpression, ParseError> {
        if !self.check(TokenKind::Identifier) {
            return Err(self.error_here(ParseErrorKind::InvalidTypeAnnotation {
                found: self.found(),
            }));
        }

        let start = self.start_position();
        let name = self.advance().lexeme;

        if !self.eat(TokenKind::LeftBracket) {
            return Ok(TypeExpression::Named(NamedType {
                name,
                span: self.span_from(start),
            }));
        }

        let mut arguments = vec![self.parse_type_argument()?];

        while self.eat(TokenKind::Comma) {
            arguments.push(self.parse_type_argument()?);
        }

        self.expect_closing(TokenKind::RightBracket, "]")?;

        Ok(TypeExpression::Generic(GenericType {
            name,
            arguments,
            span: self.span_from(start),
        }))
    }

    fn parse_type_argument(&mut self) -> Result<TypeArgument, ParseError> {
        if self.check(TokenKind::IntegerLiteral) {
            let token = self.advance();
            let size = token
                .lexeme
                .parse::<usize>()
                .map_err(|_| ParseError::new(ParseErrorKind::IntegerOutOfRange, token.span))?;

            return Ok(TypeArgument::Integer(size));
        }

        Ok(TypeArgument::Type(self.parse_type()?))
    }
}