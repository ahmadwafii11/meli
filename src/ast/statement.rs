use super::expression::{Expression, Identifier};
use super::types::TypeExpression;

use crate::span::Span;

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub statements: Vec<Statement>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    VariableDeclaration(VariableDeclaration),
    ConstantDeclaration(ConstantDeclaration),
    Assignment(Assignment),
    FunctionDefinition(FunctionDefinition),
    StructDefinition(StructDefinition),
    Conditional(Conditional),
    Match(MatchStatement),
    ForLoop(ForLoop),
    WhileLoop(WhileLoop),
    Return(ReturnStatement),
    Break(BreakStatement),
    Continue(ContinueStatement),
    Show(ShowStatement),
    Import(ImportStatement),
    Expression(ExpressionStatement),
}

impl Statement {
    pub fn span(&self) -> Span {
        match self {
            Statement::VariableDeclaration(node) => node.span,
            Statement::ConstantDeclaration(node) => node.span,
            Statement::Assignment(node) => node.span,
            Statement::FunctionDefinition(node) => node.span,
            Statement::StructDefinition(node) => node.span,
            Statement::Conditional(node) => node.span,
            Statement::Match(node) => node.span,
            Statement::ForLoop(node) => node.span,
            Statement::WhileLoop(node) => node.span,
            Statement::Return(node) => node.span,
            Statement::Break(node) => node.span,
            Statement::Continue(node) => node.span,
            Statement::Show(node) => node.span,
            Statement::Import(node) => node.span,
            Statement::Expression(node) => node.span,
        }
    }
}

// `let x: i32 be 1` (immutable) or `var x be 1` (mutable).
#[derive(Debug, Clone, PartialEq)]
pub struct VariableDeclaration {
    pub mutable: bool,
    pub name: Identifier,
    pub type_annotation: Option<TypeExpression>,
    pub value: Expression,
    pub span: Span,
}

// `define MAX as 100`
#[derive(Debug, Clone, PartialEq)]
pub struct ConstantDeclaration {
    pub name: Identifier,
    pub value: Expression,
    pub span: Span,
}

// `set x to 2`, or `set xs[0].name to 2` when `path` is not empty.
#[derive(Debug, Clone, PartialEq)]
pub struct Assignment {
    pub target: Identifier,
    pub path: Vec<Accessor>,
    pub value: Expression,
    pub span: Span,
}

// One step of the target of `set`: `[i]` or `.name`.
#[derive(Debug, Clone, PartialEq)]
pub enum Accessor {
    Index(Expression),
    Field(Identifier),
}

// `define struct Point:` and one `name: type` line per field.
#[derive(Debug, Clone, PartialEq)]
pub struct StructDefinition {
    pub name: Identifier,
    pub fields: Vec<FieldDeclaration>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldDeclaration {
    pub name: Identifier,
    pub type_annotation: TypeExpression,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Parameter {
    pub name: Identifier,
    pub type_annotation: TypeExpression,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub statements: Vec<Statement>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FunctionDefinition {
    pub name: Identifier,
    pub parameters: Vec<Parameter>,
    pub return_type: Option<TypeExpression>,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConditionalBranch {
    pub condition: Expression,
    pub body: Block,
    pub span: Span,
}

// `when` plus any number of `otherwise when` branches, then an optional `otherwise`.
#[derive(Debug, Clone, PartialEq)]
pub struct Conditional {
    pub branches: Vec<ConditionalBranch>,
    pub else_body: Option<Block>,
    pub span: Span,
}

// `match value:` followed by indented `case` blocks.
#[derive(Debug, Clone, PartialEq)]
pub struct MatchStatement {
    pub scrutinee: Expression,
    pub cases: Vec<MatchCase>,
    pub span: Span,
}

// `case some(x):` and its block.
#[derive(Debug, Clone, PartialEq)]
pub struct MatchCase {
    pub pattern: Pattern,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pattern {
    pub kind: PatternKind,
    pub span: Span,
}

// A name in a pattern is `None` when it was written as `_`.
#[derive(Debug, Clone, PartialEq)]
pub enum PatternKind {
    Some(Option<Identifier>),
    None,
    Ok(Option<Identifier>),
    Fail(Option<Identifier>),
    Wildcard,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ForLoop {
    pub variable: Identifier,
    pub iterable: Expression,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WhileLoop {
    pub condition: Expression,
    pub body: Block,
    pub span: Span,
}

// `break`: leaves the innermost loop.
#[derive(Debug, Clone, PartialEq)]
pub struct BreakStatement {
    pub span: Span,
}

// `continue`: goes on with the next round of the innermost loop.
#[derive(Debug, Clone, PartialEq)]
pub struct ContinueStatement {
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReturnStatement {
    pub value: Option<Expression>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShowStatement {
    pub value: Expression,
    pub span: Span,
}

// `use ml.layers` -> path = ["ml", "layers"]
#[derive(Debug, Clone, PartialEq)]
pub struct ImportStatement {
    pub path: Vec<Identifier>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExpressionStatement {
    pub expression: Expression,
    pub span: Span,
}