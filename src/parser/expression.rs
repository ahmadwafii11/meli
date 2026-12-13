use super::{ParseError, ParseErrorKind, Parser};

use crate::ast::*;
use crate::lexer::TokenKind;

// Binding powers, from loosest to tightest.
const OR: u8 = 1;
const AND: u8 = 2;
const COMPARISON: u8 = 3;
const RANGE: u8 = 4;
const ADDITIVE: u8 = 5;
const MULTIPLICATIVE: u8 = 6;

impl Parser {
    pub(super) fn parse_expression(&mut self) -> Result<Expression, ParseError> {
        self.parse_binary(OR)
    }

    fn parse_binary(&mut self, min: u8) -> Result<Expression, ParseError> {
        let mut left = self.parse_unary()?;

        loop {
            let kind = self.peek_kind();

            let Some(precedence) = binary_precedence(kind) else {
                break;
            };

            if precedence < min {
                break;
            }

            let start = left.span().start;

            left = match kind {
                TokenKind::Is => {
                    self.advance();
                    let operator = self.parse_comparison_operator()?;
                    let right = self.parse_binary(RANGE)?;

                    if self.check(TokenKind::Is) {
                        return Err(self.error_here(ParseErrorKind::ChainedComparison));
                    }

                    self.make_binary(left, operator, right, start)
                }
                TokenKind::Range => {
                    self.advance();
                    let right = self.parse_binary(ADDITIVE)?;

                    if self.check(TokenKind::Range) {
                        return Err(self.error_here(ParseErrorKind::ChainedRange));
                    }

                    Expression::Range(RangeExpression {
                        start: Box::new(left),
                        end: Box::new(right),
                        inclusive: false,
                        span: self.span_from(start),
                    })
                }
                _ => {
                    self.advance();
                    let right = self.parse_binary(precedence + 1)?;

                    self.make_binary(left, arithmetic_operator(kind), right, start)
                }
            };
        }

        Ok(left)
    }

    fn make_binary(
        &self,
        left: Expression,
        operator: BinaryOperator,
        right: Expression,
        start: crate::span::Position,
    ) -> Expression {
        Expression::Binary(BinaryExpression {
            left: Box::new(left),
            operator,
            right: Box::new(right),
            span: self.span_from(start),
        })
    }

    // Parses the words after `is`: `equal to`, `not equal to`, `greater than`, `less than`, `at least`, `at most`.
    fn parse_comparison_operator(&mut self) -> Result<BinaryOperator, ParseError> {
        let operator = match self.peek_kind() {
            TokenKind::Equal => {
                self.advance();
                self.expect_word(TokenKind::To, "`to`")?;
                BinaryOperator::Equal
            }
            TokenKind::Not => {
                self.advance();
                self.expect_word(TokenKind::Equal, "`equal`")?;
                self.expect_word(TokenKind::To, "`to`")?;
                BinaryOperator::NotEqual
            }
            TokenKind::Greater => {
                self.advance();
                self.expect_word(TokenKind::Than, "`than`")?;
                BinaryOperator::Greater
            }
            TokenKind::Less => {
                self.advance();
                self.expect_word(TokenKind::Than, "`than`")?;
                BinaryOperator::Less
            }
            TokenKind::At => {
                self.advance();

                match self.peek_kind() {
                    TokenKind::Least => {
                        self.advance();
                        BinaryOperator::GreaterEqual
                    }
                    TokenKind::Most => {
                        self.advance();
                        BinaryOperator::LessEqual
                    }
                    _ => {
                        return Err(self.error_here(ParseErrorKind::InvalidOperatorSequence {
                            expected: "`least` or `most`",
                            found: self.found(),
                        }))
                    }
                }
            }
            _ => {
                return Err(self.error_here(ParseErrorKind::InvalidOperatorSequence {
                    expected: "`equal to`, `not equal to`, `greater than`, `less than`, `at least` or `at most`",
                    found: self.found(),
                }))
            }
        };

        Ok(operator)
    }

    fn expect_word(&mut self, kind: TokenKind, expected: &'static str) -> Result<(), ParseError> {
        if self.eat(kind) {
            Ok(())
        } else {
            Err(self.error_here(ParseErrorKind::InvalidOperatorSequence {
                expected,
                found: self.found(),
            }))
        }
    }

    fn parse_unary(&mut self) -> Result<Expression, ParseError> {
        let operator = match self.peek_kind() {
            TokenKind::Minus => UnaryOperator::Negate,
            TokenKind::Not => UnaryOperator::Not,
            _ => return self.parse_postfix(),
        };

        let start = self.start_position();

        self.advance();

        let operand = self.parse_unary()?;

        Ok(Expression::Unary(UnaryExpression {
            operator,
            operand: Box::new(operand),
            span: self.span_from(start),
        }))
    }

    // Function calls and indexing: primary { "(" [ arguments ] ")" | "[" expression "]" }
    fn parse_postfix(&mut self) -> Result<Expression, ParseError> {
        let mut expression = self.parse_primary()?;

        loop {
            let start = expression.span().start;

            match self.peek_kind() {
                TokenKind::Dot => {
                    self.advance();

                    if !matches!(
                        self.peek_kind(),
                        TokenKind::Identifier | TokenKind::IntegerLiteral
                    ) {
                        return Err(self.error_here(ParseErrorKind::InvalidFieldName {
                            found: self.found(),
                        }));
                    }

                    let token = self.advance();

                    expression = Expression::Field(FieldExpression {
                        target: Box::new(expression),
                        field: Identifier {
                            name: token.lexeme,
                            span: token.span,
                        },
                        span: self.span_from(start),
                    });
                }
                TokenKind::LeftParen => {
                    self.advance();

                    // `Point(x: 1, y: 2)`: arguments with names make a struct value.
                    if let Expression::Identifier(name) = &expression {
                        if self.check(TokenKind::Identifier)
                            && self.peek_kind_at(1) == TokenKind::Colon
                        {
                            let name = name.clone();
                            let fields = self.parse_field_inits()?;

                            expression = Expression::Struct(StructLiteral {
                                name,
                                fields,
                                span: self.span_from(start),
                            });

                            continue;
                        }
                    }

                    let arguments = self.parse_expression_list(TokenKind::RightParen)?;

                    self.expect_closing(TokenKind::RightParen, ")")?;

                    expression = Expression::Call(FunctionCall {
                        callee: Box::new(expression),
                        arguments,
                        span: self.span_from(start),
                    });
                }
                TokenKind::LeftBracket => {
                    self.advance();

                    let index = self.parse_expression()?;

                    self.expect_closing(TokenKind::RightBracket, "]")?;

                    expression = Expression::Index(IndexExpression {
                        target: Box::new(expression),
                        index: Box::new(index),
                        span: self.span_from(start),
                    });
                }
                _ => break,
            }
        }

        Ok(expression)
    }

    // `name: expression { "," name: expression } ")"`, after the `(`.
    fn parse_field_inits(&mut self) -> Result<Vec<FieldInit>, ParseError> {
        let mut fields = Vec::new();

        loop {
            let start = self.start_position();

            if !(self.check(TokenKind::Identifier) && self.peek_kind_at(1) == TokenKind::Colon) {
                return Err(self.error_here(ParseErrorKind::MixedFieldArguments));
            }

            let name = self.parse_identifier("a field name")?;

            self.advance(); // :

            let value = self.parse_expression()?;

            fields.push(FieldInit {
                name,
                value,
                span: self.span_from(start),
            });

            if !self.eat(TokenKind::Comma) {
                break;
            }
        }

        self.expect_closing(TokenKind::RightParen, ")")?;

        Ok(fields)
    }

    // Comma-separated expressions up to (not including) `close`.
    // A trailing comma is rejected because an expression must follow each comma.
    fn parse_expression_list(&mut self, close: TokenKind) -> Result<Vec<Expression>, ParseError> {
        let mut items = Vec::new();

        if self.check(close) {
            return Ok(items);
        }

        items.push(self.parse_expression()?);

        while self.eat(TokenKind::Comma) {
            items.push(self.parse_expression()?);
        }

        Ok(items)
    }

    // The value of `let`, `var`, `set` and `return`. 
    // A lambda with a block body is allowed here only; it ends with its own dedent, so the second part is true when no newline is left to expect.
    pub(super) fn parse_statement_value(&mut self) -> Result<(Expression, bool), ParseError> {
        if self.check(TokenKind::Function) {
            let lambda = self.parse_lambda(true)?;
            let block = matches!(
                &lambda,
                Expression::Lambda(node) if matches!(node.body, LambdaBody::Block(_))
            );

            return Ok((lambda, block));
        }

        Ok((self.parse_expression()?, false))
    }

    // `function` [ name ] `(` [ name [ `:` type ] { `,` name [ `:` type ] } ] `)` then either `->` expression, or [ `returns` type ] and an indented block.
    pub(super) fn parse_lambda(&mut self, allow_block: bool) -> Result<Expression, ParseError> {
        let start = self.start_position();

        self.advance(); // function

        let name = if self.check(TokenKind::Identifier) {
            Some(self.parse_identifier("a function name")?)
        } else {
            None
        };

        if !self.eat(TokenKind::LeftParen) {
            return Err(self.error_here(ParseErrorKind::InvalidFunctionDeclaration {
                expected: "`(` after `function`",
                found: self.found(),
            }));
        }

        let mut parameters = Vec::new();

        if !self.check(TokenKind::RightParen) {
            parameters.push(self.parse_lambda_parameter()?);

            while self.eat(TokenKind::Comma) {
                parameters.push(self.parse_lambda_parameter()?);
            }
        }

        self.expect_closing(TokenKind::RightParen, ")")?;

        if self.check(TokenKind::Returns) || self.check(TokenKind::Colon) {
            if !allow_block {
                return Err(self.error_here(ParseErrorKind::BlockLambdaNotAllowedHere));
            }

            let return_type = if self.eat(TokenKind::Returns) {
                Some(self.parse_type()?)
            } else {
                None
            };

            let block = self.parse_block()?;

            return Ok(Expression::Lambda(Box::new(LambdaExpression {
                name,
                parameters,
                return_type,
                body: LambdaBody::Block(block),
                span: self.span_from(start),
            })));
        }

        if !self.eat(TokenKind::Arrow) {
            return Err(self.error_here(ParseErrorKind::InvalidFunctionDeclaration {
                expected: "`->` and an expression, or `:` and a block, after the parameters",
                found: self.found(),
            }));
        }

        let body = Box::new(self.parse_expression()?);

        Ok(Expression::Lambda(Box::new(LambdaExpression {
            name,
            parameters,
            return_type: None,
            body: LambdaBody::Expression(body),
            span: self.span_from(start),
        })))
    }

    fn parse_lambda_parameter(&mut self) -> Result<LambdaParameter, ParseError> {
        let start = self.start_position();
        let name = self.parse_identifier("a parameter name")?;
        let type_annotation = if self.eat(TokenKind::Colon) {
            Some(self.parse_type()?)
        } else {
            None
        };

        Ok(LambdaParameter {
            name,
            type_annotation,
            span: self.span_from(start),
        })
    }

    fn parse_primary(&mut self) -> Result<Expression, ParseError> {
        match self.peek_kind() {
            TokenKind::IntegerLiteral
            | TokenKind::FloatLiteral
            | TokenKind::StringLiteral
            | TokenKind::CharLiteral
            | TokenKind::True
            | TokenKind::False => {
                let token = self.advance();

                Ok(Expression::Literal(self.literal_from_token(&token)?))
            }
            TokenKind::FormatString => {
                let token = self.advance();

                self.parse_format_string(&token)
            }
            TokenKind::Function => self.parse_lambda(false),
            TokenKind::Identifier => {
                let token = self.advance();

                Ok(Expression::Identifier(Identifier {
                    name: token.lexeme,
                    span: token.span,
                }))
            }
            TokenKind::LeftParen => {
                let start = self.start_position();

                self.advance();

                let inner = self.parse_expression()?;

                // `(a, b)` is a tuple.
                if self.check(TokenKind::Comma) {
                    let mut elements = vec![inner];

                    while self.eat(TokenKind::Comma) {
                        elements.push(self.parse_expression()?);
                    }

                    self.expect_closing(TokenKind::RightParen, ")")?;

                    return Ok(Expression::Tuple(TupleExpression {
                        elements,
                        span: self.span_from(start),
                    }));
                }

                self.expect_closing(TokenKind::RightParen, ")")?;

                Ok(Expression::Grouping(GroupingExpression {
                    expression: Box::new(inner),
                    span: self.span_from(start),
                }))
            }
            TokenKind::LeftBracket => {
                let start = self.start_position();

                self.advance();

                let elements = self.parse_expression_list(TokenKind::RightBracket)?;

                self.expect_closing(TokenKind::RightBracket, "]")?;

                Ok(Expression::Array(ArrayExpression {
                    elements,
                    span: self.span_from(start),
                }))
            }
            _ => Err(self.error_here(ParseErrorKind::MissingExpression {
                found: self.found(),
            })),
        }
    }
}

fn binary_precedence(kind: TokenKind) -> Option<u8> {
    match kind {
        TokenKind::Or => Some(OR),
        TokenKind::And => Some(AND),
        TokenKind::Is => Some(COMPARISON),
        TokenKind::Range => Some(RANGE),
        TokenKind::Plus | TokenKind::Minus => Some(ADDITIVE),
        TokenKind::Star | TokenKind::Slash | TokenKind::Percent | TokenKind::MatrixMultiply => {
            Some(MULTIPLICATIVE)
        }
        _ => None,
    }
}

fn arithmetic_operator(kind: TokenKind) -> BinaryOperator {
    match kind {
        TokenKind::Or => BinaryOperator::Or,
        TokenKind::And => BinaryOperator::And,
        TokenKind::Plus => BinaryOperator::Add,
        TokenKind::Minus => BinaryOperator::Subtract,
        TokenKind::Star => BinaryOperator::Multiply,
        TokenKind::Slash => BinaryOperator::Divide,
        TokenKind::Percent => BinaryOperator::Modulo,
        TokenKind::MatrixMultiply => BinaryOperator::MatrixMultiply,
        _ => unreachable!("not a simple binary operator"),
    }
}