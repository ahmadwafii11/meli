use crate::ast::{Block, TypeExpression};
use crate::span::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum Expression {
    Literal(LiteralExpression),
    Identifier(Identifier),
    Unary(UnaryExpression),
    Binary(BinaryExpression),
    Call(FunctionCall),
    Index(IndexExpression),
    Grouping(GroupingExpression),
    Range(RangeExpression),
    Array(ArrayExpression),
    Interpolated(InterpolatedString),
    Lambda(Box<LambdaExpression>),
    Tuple(TupleExpression),
    Field(FieldExpression),
    Struct(StructLiteral),
}

impl Expression {
    pub fn span(&self) -> Span {
        match self {
            Expression::Literal(node) => node.span,
            Expression::Identifier(node) => node.span,
            Expression::Unary(node) => node.span,
            Expression::Binary(node) => node.span,
            Expression::Call(node) => node.span,
            Expression::Index(node) => node.span,
            Expression::Grouping(node) => node.span,
            Expression::Range(node) => node.span,
            Expression::Array(node) => node.span,
            Expression::Interpolated(node) => node.span,
            Expression::Lambda(node) => node.span,
            Expression::Tuple(node) => node.span,
            Expression::Field(node) => node.span,
            Expression::Struct(node) => node.span,
        }
    }

    // `xs`, `xs[i][j]` or `p.items[i].name`: the variable at the root and the steps from it, outermost first. 
    // None when the expression is not such a place (a call, a literal, ...).
    pub fn as_place(&self) -> Option<(&Identifier, Vec<PlaceStep<'_>>)> {
        let mut steps = Vec::new();
        let mut current = self;

        loop {
            match current {
                Expression::Identifier(root) => {
                    steps.reverse();

                    return Some((root, steps));
                }
                Expression::Index(node) => {
                    steps.push(PlaceStep::Index(node.index.as_ref()));
                    current = node.target.as_ref();
                }
                Expression::Field(node) => {
                    steps.push(PlaceStep::Field(&node.field));
                    current = node.target.as_ref();
                }
                _ => return None,
            }
        }
    }
}

// One step from a variable to a part of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlaceStep<'a> {
    Index(&'a Expression),
    Field(&'a Identifier),
}

// `(1, "a")`: two or more elements.
#[derive(Debug, Clone, PartialEq)]
pub struct TupleExpression {
    pub elements: Vec<Expression>,
    pub span: Span,
}

// `p.x` or `pair.0`; for a tuple the name is the digits of the position.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldExpression {
    pub target: Box<Expression>,
    pub field: Identifier,
    pub span: Span,
}

// `Point(x: 1.0, y: 2.0)`
#[derive(Debug, Clone, PartialEq)]
pub struct StructLiteral {
    pub name: Identifier,
    pub fields: Vec<FieldInit>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldInit {
    pub name: Identifier,
    pub value: Expression,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Literal {
    Integer(i64),
    Float(f64),
    Boolean(bool),
    String(String),
    Char(char),
}

// A literal value together with the place it was written.
#[derive(Debug, Clone, PartialEq)]
pub struct LiteralExpression {
    pub value: Literal,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Identifier {
    pub name: String,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOperator {
    Negate,
    Not,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnaryExpression {
    pub operator: UnaryOperator,
    pub operand: Box<Expression>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    MatrixMultiply,
    Equal,
    NotEqual,
    Greater,
    Less,
    GreaterEqual,
    LessEqual,
    And,
    Or,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinaryExpression {
    pub left: Box<Expression>,
    pub operator: BinaryOperator,
    pub right: Box<Expression>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FunctionCall {
    pub callee: Box<Expression>,
    pub arguments: Vec<Expression>,
    pub span: Span,
}

// `xs[i]`
#[derive(Debug, Clone, PartialEq)]
pub struct IndexExpression {
    pub target: Box<Expression>,
    pub index: Box<Expression>,
    pub span: Span,
}

// Parentheses are kept in the tree so that source layout is not lost.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupingExpression {
    pub expression: Box<Expression>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RangeExpression {
    pub start: Box<Expression>,
    pub end: Box<Expression>,
    pub inclusive: bool,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArrayExpression {
    pub elements: Vec<Expression>,
    pub span: Span,
}

// `f"Score: {score * 2}!"`: text and expressions, joined into one String.
// `function(n: i32) -> n * 2`: an anonymous function with one expression as its body.
#[derive(Debug, Clone, PartialEq)]
pub struct LambdaExpression {
    pub name: Option<Identifier>, // `function fact(n: i32) returns i32:`: visible only inside its own body.
    pub parameters: Vec<LambdaParameter>,
    pub return_type: Option<TypeExpression>, // Only the block form can write it: `function(n: i32) returns i32:`.
    pub body: LambdaBody,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LambdaBody {
    Expression(Box<Expression>), // `function(n) -> n * 2`
    Block(Block), // `function(n):` followed by an indented block.
}

#[derive(Debug, Clone, PartialEq)]
pub struct LambdaParameter {
    pub name: Identifier,
    pub type_annotation: Option<TypeExpression>, // Left out when the context tells the type: `map(xs, function(n) -> n + 1)`.
    pub span: Span,
}

// An expression is turned into text like `show` prints it.
#[derive(Debug, Clone, PartialEq)]
pub struct InterpolatedString {
    pub parts: Vec<StringPart>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StringPart {
    Text(String), // Already decoded: escapes are resolved and `{{` is `{`.
    Expression(Expression),
}