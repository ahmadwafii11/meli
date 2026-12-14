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
    Destructuring(Destructuring),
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
            Statement::Destructuring(node) => node.span,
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

#[derive(Debug, Clone, PartialEq)]
pub enum PatternKind {
    Wildcard, // `_`: matches anything and binds nothing.
    Binding(Identifier), // `name`: matches anything and binds it. Only inside another pattern.
    None, // `none`
    Some(Box<Pattern>), // `some(p)`, `ok(p)` and `fail(p)`
    Ok(Box<Pattern>),
    Fail(Box<Pattern>),
    Tuple(Vec<Pattern>), // `(p, q)`: two or more patterns, by position.
    Struct { name: Identifier, fields: Vec<FieldPattern> }, // `Point(x: p, y: q)`: fields left out match anything.
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldPattern {
    pub name: Identifier,
    pub pattern: Pattern,
    pub span: Span,
}

impl Pattern {
    // The names this pattern binds, from left to right.
    pub fn bindings(&self) -> Vec<&Identifier> {
        let mut found = Vec::new();

        self.collect_bindings(&mut found);

        found
    }

    fn collect_bindings<'p>(&'p self, found: &mut Vec<&'p Identifier>) {
        match &self.kind {
            PatternKind::Wildcard | PatternKind::None => {}
            PatternKind::Binding(name) => found.push(name),
            PatternKind::Some(inner) | PatternKind::Ok(inner) | PatternKind::Fail(inner) => {
                inner.collect_bindings(found)
            }
            PatternKind::Tuple(items) => {
                for item in items {
                    item.collect_bindings(found);
                }
            }
            PatternKind::Struct { fields, .. } => {
                for field in fields {
                    field.pattern.collect_bindings(found);
                }
            }
        }
    }
}

// `let (a, b) be pair` and `var Point(x: a, y: b) be p`: a pattern that always matches.
#[derive(Debug, Clone, PartialEq)]
pub struct Destructuring {
    pub mutable: bool,
    pub pattern: Pattern,
    pub value: Expression,
    pub span: Span,
}

// What `repeat for each` gives each item to: one name, or a pattern that always matches.
#[derive(Debug, Clone, PartialEq)]
pub enum LoopTarget {
    Variable(Identifier),
    Pattern(Pattern),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ForLoop {
    pub target: LoopTarget,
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