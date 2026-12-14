use super::{ParseError, ParseErrorKind, Parser};

use crate::ast::*;
use crate::lexer::TokenKind;

impl Parser {
    pub(super) fn parse_statement(&mut self) -> Result<Statement, ParseError> {
        match self.peek_kind() {
            TokenKind::Indent => Err(self.error_here(ParseErrorKind::UnexpectedIndent)),
            TokenKind::Let | TokenKind::Var => self.parse_variable_declaration(),
            TokenKind::Define => {
                if self.peek_kind_at(1) == TokenKind::Function {
                    self.parse_function_definition()
                } else if self.peek_kind_at(1) == TokenKind::Struct {
                    self.parse_struct_definition()
                } else {
                    self.parse_constant_declaration()
                }
            }
            TokenKind::Set => self.parse_assignment(),
            TokenKind::Show => self.parse_show(),
            TokenKind::Use => self.parse_import(),
            TokenKind::Return => self.parse_return(),
            TokenKind::Break => self.parse_break(),
            TokenKind::Continue => self.parse_continue(),
            TokenKind::When => self.parse_conditional(),
            TokenKind::Repeat => self.parse_loop(),
            TokenKind::Match => self.parse_match(),
            TokenKind::Case => Err(
                self.error_here(ParseErrorKind::InvalidConditionalStructure {
                    reason: "`case` without a preceding `match`",
                }),
            ),
            TokenKind::Otherwise => Err(self.error_here(
                ParseErrorKind::InvalidConditionalStructure {
                    reason: "`otherwise` without a preceding `when`",
                },
            )),
            _ => self.parse_expression_statement(),
        }
    }

    pub(super) fn parse_identifier(&mut self, expected: &str) -> Result<Identifier, ParseError> {
        let token = self.expect(TokenKind::Identifier, expected)?;

        Ok(Identifier {
            name: token.lexeme,
            span: token.span,
        })
    }

    // let name [ ":" type ] be expression
    fn parse_variable_declaration(&mut self) -> Result<Statement, ParseError> {
        let start = self.start_position();
        let mutable = self.advance().kind == TokenKind::Var;

        // `let (a, b) be pair` and `let Point(x: a) be p`
        if self.at_destructuring_pattern() {
            let pattern = self.parse_pattern(false)?;

            self.expect(TokenKind::Be, "`be`")?;

            let value = self.parse_expression()?;
            let span = self.span_from(start);

            self.expect_newline()?;

            return Ok(Statement::Destructuring(Destructuring {
                mutable,
                pattern,
                value,
                span,
            }));
        }

        let name = self.parse_identifier("a variable name")?;

        let type_annotation = if self.eat(TokenKind::Colon) {
            Some(self.parse_type()?)
        } else {
            None
        };

        self.expect(TokenKind::Be, "`be`")?;

        let (value, block) = self.parse_statement_value()?;
        let span = self.span_from(start);

        if !block {
            self.expect_newline()?;
        }

        Ok(Statement::VariableDeclaration(VariableDeclaration {
            mutable,
            name,
            type_annotation,
            value,
            span,
        }))
    }

    // define NAME as expression
    fn parse_constant_declaration(&mut self) -> Result<Statement, ParseError> {
        let start = self.start_position();

        self.advance(); // define

        let name = self.parse_identifier("a constant name")?;

        self.expect(TokenKind::As, "`as`")?;

        let value = self.parse_expression()?;
        let span = self.span_from(start);

        self.expect_newline()?;

        Ok(Statement::ConstantDeclaration(ConstantDeclaration {
            name,
            value,
            span,
        }))
    }

    // set name { "[" expression "]" } to expression
    fn parse_assignment(&mut self) -> Result<Statement, ParseError> {
        let start = self.start_position();

        self.advance(); // set

        let target = self.parse_identifier("a variable name")?;
        let mut path = Vec::new();

        loop {
            if self.eat(TokenKind::LeftBracket) {
                path.push(Accessor::Index(self.parse_expression()?));
                self.expect_closing(TokenKind::RightBracket, "]")?;
            } else if self.eat(TokenKind::Dot) {
                if !matches!(
                    self.peek_kind(),
                    TokenKind::Identifier | TokenKind::IntegerLiteral
                ) {
                    return Err(self.error_here(ParseErrorKind::InvalidFieldName {
                        found: self.found(),
                    }));
                }

                let token = self.advance();

                path.push(Accessor::Field(Identifier {
                    name: token.lexeme,
                    span: token.span,
                }));
            } else {
                break;
            }
        }

        self.expect(TokenKind::To, "`to`")?;

        let (value, block) = self.parse_statement_value()?;
        let span = self.span_from(start);

        if !block {
            self.expect_newline()?;
        }

        Ok(Statement::Assignment(Assignment {
            target,
            path,
            value,
            span,
        }))
    }

    fn parse_show(&mut self) -> Result<Statement, ParseError> {
        let start = self.start_position();

        self.advance(); // show

        let value = self.parse_expression()?;
        let span = self.span_from(start);

        self.expect_newline()?;

        Ok(Statement::Show(ShowStatement { value, span }))
    }

    // use name { "." name }
    fn parse_import(&mut self) -> Result<Statement, ParseError> {
        let start = self.start_position();

        self.advance(); // use

        let mut path = vec![self.parse_identifier("a module name")?];

        while self.eat(TokenKind::Dot) {
            path.push(self.parse_identifier("a module name")?);
        }

        let span = self.span_from(start);

        self.expect_newline()?;

        Ok(Statement::Import(ImportStatement { path, span }))
    }

    fn parse_break(&mut self) -> Result<Statement, ParseError> {
        let start = self.start_position();

        self.advance(); // break

        let span = self.span_from(start);

        self.expect_newline()?;

        Ok(Statement::Break(BreakStatement { span }))
    }

    fn parse_continue(&mut self) -> Result<Statement, ParseError> {
        let start = self.start_position();

        self.advance(); // continue

        let span = self.span_from(start);

        self.expect_newline()?;

        Ok(Statement::Continue(ContinueStatement { span }))
    }

    fn parse_return(&mut self) -> Result<Statement, ParseError> {
        let start = self.start_position();

        self.advance(); // return

        let (value, block) = match self.peek_kind() {
            TokenKind::Newline | TokenKind::Eof | TokenKind::Dedent => (None, false),
            _ => {
                let (value, block) = self.parse_statement_value()?;

                (Some(value), block)
            }
        };

        let span = self.span_from(start);

        if !block {
            self.expect_newline()?;
        }

        Ok(Statement::Return(ReturnStatement { value, span }))
    }

    fn parse_expression_statement(&mut self) -> Result<Statement, ParseError> {
        let expression = self.parse_expression()?;
        let span = expression.span();

        self.expect_newline()?;

        Ok(Statement::Expression(ExpressionStatement {
            expression,
            span,
        }))
    }

    // define function name "(" [ parameters ] ")" [ returns type ] block
    fn parse_function_definition(&mut self) -> Result<Statement, ParseError> {
        let start = self.start_position();

        self.advance(); // define
        self.advance(); // function

        let name = self.parse_identifier("a function name")?;

        if !self.eat(TokenKind::LeftParen) {
            return Err(self.error_here(ParseErrorKind::InvalidFunctionDeclaration {
                expected: "`(`",
                found: self.found(),
            }));
        }

        let mut parameters = Vec::new();

        if !self.check(TokenKind::RightParen) {
            parameters.push(self.parse_parameter()?);

            while self.eat(TokenKind::Comma) {
                parameters.push(self.parse_parameter()?);
            }
        }

        self.expect_closing(TokenKind::RightParen, ")")?;

        let return_type = if self.eat(TokenKind::Returns) {
            Some(self.parse_type()?)
        } else {
            None
        };

        let body = self.parse_block()?;

        Ok(Statement::FunctionDefinition(FunctionDefinition {
            name,
            parameters,
            return_type,
            body,
            span: self.span_from(start),
        }))
    }

    // define struct Name ":" NEWLINE INDENT { field ":" type NEWLINE } DEDENT
    fn parse_struct_definition(&mut self) -> Result<Statement, ParseError> {
        let start = self.start_position();

        self.advance(); // define
        self.advance(); // struct

        let name = self.parse_identifier("a struct name")?;

        self.expect_colon()?;

        if !self.eat(TokenKind::Newline) || !self.eat(TokenKind::Indent) {
            return Err(self.error_here(ParseErrorKind::MissingBlock {
                found: self.found(),
            }));
        }

        let mut fields = Vec::new();

        loop {
            self.skip_newlines();

            match self.peek_kind() {
                TokenKind::Dedent => {
                    self.advance();
                    break;
                }
                TokenKind::Eof => break,
                _ => {
                    let field_start = self.start_position();
                    let field = self.parse_identifier("a field name")?;

                    if !self.eat(TokenKind::Colon) {
                        return Err(self.error_here(ParseErrorKind::InvalidFunctionDeclaration {
                            expected: "`:` and a type after the field name",
                            found: self.found(),
                        }));
                    }

                    let type_annotation = self.parse_type()?;
                    let span = self.span_from(field_start);

                    self.expect_newline()?;

                    fields.push(FieldDeclaration {
                        name: field,
                        type_annotation,
                        span,
                    });
                }
            }
        }

        Ok(Statement::StructDefinition(StructDefinition {
            name,
            fields,
            span: self.span_from(start),
        }))
    }

    // name ":" type
    fn parse_parameter(&mut self) -> Result<Parameter, ParseError> {
        let start = self.start_position();
        let name = self.parse_identifier("a parameter name")?;

        if !self.eat(TokenKind::Colon) {
            return Err(self.error_here(ParseErrorKind::InvalidFunctionDeclaration {
                expected: "`:` and a type after the parameter name",
                found: self.found(),
            }));
        }

        let type_annotation = self.parse_type()?;

        Ok(Parameter {
            name,
            type_annotation,
            span: self.span_from(start),
        })
    }

    // when cond block { otherwise when cond block } [ otherwise block ]
    fn parse_conditional(&mut self) -> Result<Statement, ParseError> {
        let start = self.start_position();
        let mut branches = Vec::new();
        let mut else_body = None;

        self.advance(); // when
        branches.push(self.parse_branch_rest(start)?);

        while self.check(TokenKind::Otherwise) {
            let branch_start = self.start_position();
            let is_branch = self.peek_kind_at(1) == TokenKind::When;

            if else_body.is_some() {
                return Err(
                    self.error_here(ParseErrorKind::InvalidConditionalStructure {
                        reason: if is_branch {
                            "`otherwise when` cannot follow `otherwise`"
                        } else {
                            "only one `otherwise` is allowed"
                        },
                    }),
                );
            }

            self.advance(); // otherwise

            if is_branch {
                self.advance(); // when
                branches.push(self.parse_branch_rest(branch_start)?);
            } else {
                else_body = Some(self.parse_block()?);
            }
        }

        Ok(Statement::Conditional(Conditional {
            branches,
            else_body,
            span: self.span_from(start),
        }))
    }

    // The condition and block after `when` has been consumed.
    fn parse_branch_rest(
        &mut self,
        start: crate::span::Position,
    ) -> Result<ConditionalBranch, ParseError> {
        let condition = self.parse_expression()?;
        let body = self.parse_block()?;

        Ok(ConditionalBranch {
            condition,
            body,
            span: self.span_from(start),
        })
    }

    // match expression ":" Newline Indent case { case } Dedent
    fn parse_match(&mut self) -> Result<Statement, ParseError> {
        let start = self.start_position();
        let errors_before = self.errors.len();

        self.advance(); // match

        let scrutinee = self.parse_expression()?;

        self.expect_colon()?;

        for kind in [TokenKind::Newline, TokenKind::Indent] {
            if !self.eat(kind) {
                return Err(self.error_here(ParseErrorKind::MissingBlock {
                    found: self.found(),
                }));
            }
        }

        let mut cases = Vec::new();

        loop {
            self.skip_newlines();

            match self.peek_kind() {
                TokenKind::Dedent => {
                    self.advance();
                    break;
                }
                TokenKind::Eof => break,
                _ => {
                    let before = self.current;

                    match self.parse_case() {
                        Ok(case) => cases.push(case),
                        Err(error) if self.recovering => {
                            self.recover(error);

                            if self.current == before {
                                self.advance();
                            }
                        }
                        Err(error) => return Err(error),
                    }
                }
            }
        }

        let span = self.span_from(start);

        // When every `case` was broken, those errors were reported already.
        if cases.is_empty() && self.errors.len() == errors_before {
            return Err(ParseError::new(ParseErrorKind::EmptyMatch, span));
        }

        Ok(Statement::Match(MatchStatement {
            scrutinee,
            cases,
            span,
        }))
    }

    // case pattern block
    fn parse_case(&mut self) -> Result<MatchCase, ParseError> {
        let start = self.start_position();

        if !self.eat(TokenKind::Case) {
            return Err(self.unexpected("`case`"));
        }

        let pattern = self.parse_pattern(false)?;
        let body = self.parse_block()?;

        Ok(MatchCase {
            pattern,
            body,
            span: self.span_from(start),
        })
    }

    // pattern =
    //     "_" | "none" | name (only inside another pattern)
    //   | ( "some" | "ok" | "fail" ) "(" pattern ")"
    //   | "(" pattern "," pattern { "," pattern } ")"
    //   | Name "(" field ":" pattern { "," field ":" pattern } ")"
    pub(super) fn parse_pattern(&mut self, inside: bool) -> Result<Pattern, ParseError> {
        let start = self.start_position();

        if self.check(TokenKind::LeftParen) {
            self.advance();

            let mut items = vec![self.parse_pattern(true)?];

            while self.eat(TokenKind::Comma) {
                items.push(self.parse_pattern(true)?);
            }

            self.expect_closing(TokenKind::RightParen, ")")?;

            if items.len() < 2 {
                return Err(self.error_here(ParseErrorKind::TupleNeedsTwoElements));
            }

            return Ok(Pattern {
                kind: PatternKind::Tuple(items),
                span: self.span_from(start),
            });
        }

        if !self.check(TokenKind::Identifier) {
            return Err(self.unexpected(
                "a pattern such as `some(x)`, `none`, `(a, b)`, `Point(x: a)` or `_`",
            ));
        }

        let word = self.advance();
        let followed_by_paren = self.check(TokenKind::LeftParen);

        let kind = match word.lexeme.as_str() {
            "none" => PatternKind::None,
            "_" => PatternKind::Wildcard,
            "some" | "ok" | "fail" if followed_by_paren => {
                self.advance(); // (

                let inner = Box::new(self.parse_pattern(true)?);

                self.expect_closing(TokenKind::RightParen, ")")?;

                match word.lexeme.as_str() {
                    "some" => PatternKind::Some(inner),
                    "ok" => PatternKind::Ok(inner),
                    _ => PatternKind::Fail(inner),
                }
            }
            _ if followed_by_paren => {
                self.advance(); // (

                let mut fields = Vec::new();

                loop {
                    let field_start = self.start_position();
                    let name = self.parse_identifier("a field name")?;

                    if !self.eat(TokenKind::Colon) {
                        return Err(self.unexpected("`:` and a pattern after the field name"));
                    }

                    let pattern = self.parse_pattern(true)?;

                    fields.push(FieldPattern {
                        name,
                        pattern,
                        span: self.span_from(field_start),
                    });

                    if !self.eat(TokenKind::Comma) {
                        break;
                    }
                }

                self.expect_closing(TokenKind::RightParen, ")")?;

                PatternKind::Struct {
                    name: Identifier {
                        name: word.lexeme,
                        span: word.span,
                    },
                    fields,
                }
            }
            "some" | "ok" | "fail" => {
                return Err(self.unexpected("`(` and a pattern for the value"));
            }
            _ if inside => PatternKind::Binding(Identifier {
                name: word.lexeme,
                span: word.span,
            }),
            other => {
                return Err(ParseError::new(
                    ParseErrorKind::InvalidPattern {
                        found: format!("`{other}`"),
                    },
                    word.span,
                ))
            }
        };

        Ok(Pattern {
            kind,
            span: self.span_from(start),
        })
    }

    // Whether a pattern follows rather than a plain name: `(` or `Name(`.
    fn at_destructuring_pattern(&self) -> bool {
        self.check(TokenKind::LeftParen)
            || (self.check(TokenKind::Identifier) && self.peek_kind_at(1) == TokenKind::LeftParen)
    }

    // repeat for each name in expression block | repeat while expression block
    fn parse_loop(&mut self) -> Result<Statement, ParseError> {
        let start = self.start_position();

        self.advance(); // repeat

        match self.peek_kind() {
            TokenKind::For => {
                self.advance();
                self.expect(TokenKind::Each, "`each`")?;

                let target = if self.at_destructuring_pattern() {
                    LoopTarget::Pattern(self.parse_pattern(false)?)
                } else {
                    LoopTarget::Variable(self.parse_identifier("a loop variable name")?)
                };

                self.expect(TokenKind::In, "`in`")?;

                let iterable = self.parse_expression()?;
                let body = self.parse_block()?;

                Ok(Statement::ForLoop(ForLoop {
                    target,
                    iterable,
                    body,
                    span: self.span_from(start),
                }))
            }
            TokenKind::While => {
                self.advance();

                let condition = self.parse_expression()?;
                let body = self.parse_block()?;

                Ok(Statement::WhileLoop(WhileLoop {
                    condition,
                    body,
                    span: self.span_from(start),
                }))
            }
            _ => Err(self.unexpected("`for each` or `while`")),
        }
    }

    // ":" Newline Indent statement { statement } Dedent
    pub(super) fn parse_block(&mut self) -> Result<Block, ParseError> {
        self.expect_colon()?;

        if !self.eat(TokenKind::Newline) {
            return Err(self.error_here(ParseErrorKind::MissingBlock {
                found: self.found(),
            }));
        }

        if !self.eat(TokenKind::Indent) {
            return Err(self.error_here(ParseErrorKind::MissingBlock {
                found: self.found(),
            }));
        }

        let mut statements = Vec::new();

        loop {
            self.skip_newlines();

            match self.peek_kind() {
                TokenKind::Dedent => {
                    self.advance();
                    break;
                }
                TokenKind::Eof => break,
                _ => {
                    let before = self.current;

                    match self.parse_statement() {
                        Ok(statement) => statements.push(statement),
                        Err(error) if self.recovering => {
                            self.recover(error);

                            if self.current == before {
                                self.advance();
                            }
                        }
                        Err(error) => return Err(error),
                    }
                }
            }
        }

        let span = match (statements.first(), statements.last()) {
            (Some(first), Some(last)) => {
                crate::span::Span::new(first.span().start, last.span().end)
            }
            _ => crate::span::Span::empty(self.last_end),
        };

        Ok(Block { statements, span })
    }
}