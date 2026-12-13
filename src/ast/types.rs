use crate::span::Span;

// A type written in source, such as `i32` or `Array[f32, 224, 224]`.
#[derive(Debug, Clone, PartialEq)]
pub enum TypeExpression {
    Named(NamedType),
    Generic(GenericType),
    Function(FunctionType), // `Function[i32, i32 -> bool]`
    Tuple(TupleType), // `(i32, String)`: two or more types.
}

#[derive(Debug, Clone, PartialEq)]
pub struct TupleType {
    pub elements: Vec<TypeExpression>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FunctionType {
    pub parameters: Vec<TypeExpression>,
    pub result: Box<TypeExpression>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NamedType {
    pub name: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GenericType {
    pub name: String,
    pub arguments: Vec<TypeArgument>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeArgument {
    Type(TypeExpression),
    Integer(usize),
}

impl TypeExpression {
    pub fn span(&self) -> Span {
        match self {
            TypeExpression::Named(named) => named.span,
            TypeExpression::Generic(generic) => generic.span,
            TypeExpression::Function(function) => function.span,
            TypeExpression::Tuple(tuple) => tuple.span,
        }
    }
}