use super::{ParseError, ParseErrorKind, Parser};

use crate::ast::{FunctionType, GenericType, NamedType, TupleType, TypeArgument, TypeExpression};
use crate::lexer::TokenKind;
use crate::span::Position;

impl Parser {
    // type = identifier [ "[" type_argument { "," type_argument } "]" ]
    pub(super) fn parse_type(&mut self) -> Result<TypeExpression, ParseError> {
        // `(i32, String)`
        if self.check(TokenKind::LeftParen) {
            let start = self.start_position();

            self.advance();

            let mut elements = vec![self.parse_type()?];

            while self.eat(TokenKind::Comma) {
                elements.push(self.parse_type()?);
            }

            self.expect_closing(TokenKind::RightParen, ")")?;

            if elements.len() < 2 {
                return Err(self.error_here(ParseErrorKind::TupleNeedsTwoElements));
            }

            return Ok(TypeExpression::Tuple(TupleType {
                elements,
                span: self.span_from(start),
            }));
        }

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

        if name == "Function" {
            return self.parse_function_type(start);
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

    // `Function[` [ type { "," type } ] "->" type `]`; the name and `[` are already read.
    fn parse_function_type(&mut self, start: Position) -> Result<TypeExpression, ParseError> {
        let mut parameters = Vec::new();

        if !self.check(TokenKind::Arrow) {
            parameters.push(self.parse_type()?);

            while self.eat(TokenKind::Comma) {
                parameters.push(self.parse_type()?);
            }
        }

        if !self.eat(TokenKind::Arrow) {
            return Err(self.error_here(ParseErrorKind::InvalidTypeAnnotation {
                found: self.found(),
            }));
        }

        let result = Box::new(self.parse_type()?);

        self.expect_closing(TokenKind::RightBracket, "]")?;

        Ok(TypeExpression::Function(FunctionType {
            parameters,
            result,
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