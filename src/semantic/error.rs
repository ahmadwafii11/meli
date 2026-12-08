use std::fmt;

use super::types::Type;

use crate::span::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum SemanticErrorKind {
    UndefinedName {
        name: String,
    },
    AlreadyDeclared {
        name: String,
        previous: Span,
    },
    // `set` on a `let` variable, a parameter, or a loop variable.
    AssignToImmutable {
        name: String,
    },
    AssignToConstant {
        name: String,
    },
    // `set` on a function or a module.
    AssignToNonVariable {
        name: String,
    },
    ReturnOutsideFunction,
    BreakOutsideLoop,
    ContinueOutsideLoop,
    // A function body uses a `let`/`var` declared outside the function.
    OuterVariableInFunction {
        name: String,
    },
    NotCallable {
        name: String,
    },
    WrongArgumentCount {
        name: String,
        expected: usize,
        found: usize,
    },

    // ---- type errors ----
    TypeMismatch {
        expected: Type,
        found: Type,
    },
    UnknownType {
        name: String,
    },
    // A generic type such as `Array[f32, 3]`.
    UnsupportedType {
        name: String,
    },
    UnsupportedFeature {
        feature: &'static str,
    },
    // `Array[...]` written with the wrong arguments.
    InvalidTypeArguments {
        name: String,
        expected: &'static str,
    },
    InvalidArrayLength,
    // A tensor dimension that is zero or larger than i32::MAX.
    InvalidTensorDimension,
    // A tensor literal with the wrong number of elements in one dimension.
    TensorLiteralLength {
        expected: usize,
        found: usize,
    },
    // `+ - * /` on two tensors of different shapes.
    TensorShapeMismatch {
        operator: &'static str,
        left: Type,
        right: Type,
    },
    // `@` on operands that are not 2-D tensors with matching inner dimensions.
    MatrixMultiplyShape {
        left: Type,
        right: Type,
    },
    // `zeros` or `ones` called without dimensions written out as positive whole numbers.
    InvalidTensorShapeArguments {
        function: &'static str,
    },
    TensorTooLarge {
        elements: usize,
        limit: usize,
    },
    // An argument of a tensor function that is not a tensor (or f32) of the needed kind.
    ExpectedTensor {
        found: Type,
        needs: &'static str,
    },
    // `text(x)` or `{x}` in a format string for a value that has no text form (a range).
    NotConvertibleToText {
        found: Type,
    },
    EmptyArrayLiteral,
    // An array of ranges, which are not stored.
    InvalidElementType {
        found: Type,
    },
    NotIndexable {
        found: Type,
    },
    IndexNotInteger {
        found: Type,
    },
    // A literal index that is certainly outside the array.
    ConstantIndexOutOfBounds {
        index: i64,
        length: usize,
    },
    ExpectedArray {
        found: Type,
    },
    InvalidOperandType {
        operator: &'static str,
        found: Type,
    },
    MismatchedOperands {
        operator: &'static str,
        left: Type,
        right: Type,
    },
    ConditionNotBool {
        found: Type,
    },
    NotIterable {
        found: Type,
    },
    RangeBoundNotInteger {
        found: Type,
    },
    ArgumentTypeMismatch {
        function: String,
        position: usize,
        expected: Type,
        found: Type,
    },
    ReturnTypeMismatch {
        expected: Type,
        found: Type,
    },
    ReturnValueInVoidFunction,
    MissingReturnValue {
        expected: Type,
    },
    // A call to a function that returns nothing was used as a value.
    VoidValue,
    // A function or module name was used where a value is needed.
    NotAValue {
        name: String,
    },
    ExpressionNotCallable {
        found: Type,
    },
    IntegerLiteralOutOfRange,
    FloatLiteralOutOfRange,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SemanticError {
    pub kind: SemanticErrorKind,
    pub span: Span,
}

impl SemanticError {
    pub fn new(kind: SemanticErrorKind, span: Span) -> Self {
        Self { kind, span }
    }
}

impl fmt::Display for SemanticErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SemanticErrorKind::UndefinedName { name } => write!(f, "undefined name `{name}`"),
            SemanticErrorKind::AlreadyDeclared { name, previous } => write!(
                f,
                "`{name}` is already declared in this scope (first declared at line {}, column {})",
                previous.start.line, previous.start.column
            ),
            SemanticErrorKind::AssignToImmutable { name } => {
                write!(
                    f,
                    "cannot assign to `{name}` because it is not declared with `var`"
                )
            }
            SemanticErrorKind::AssignToConstant { name } => {
                write!(f, "cannot assign to constant `{name}`")
            }
            SemanticErrorKind::AssignToNonVariable { name } => {
                write!(f, "cannot assign to `{name}` because it is not a variable")
            }
            SemanticErrorKind::ReturnOutsideFunction => {
                write!(f, "`return` is only allowed inside a function")
            }
            SemanticErrorKind::BreakOutsideLoop => {
                write!(f, "`break` is only allowed inside a loop")
            }
            SemanticErrorKind::ContinueOutsideLoop => {
                write!(f, "`continue` is only allowed inside a loop")
            }
            SemanticErrorKind::OuterVariableInFunction { name } => write!(
                f,
                "variable `{name}` is declared outside this function and cannot be used here"
            ),
            SemanticErrorKind::NotCallable { name } => write!(f, "`{name}` is not a function"),
            SemanticErrorKind::WrongArgumentCount {
                name,
                expected,
                found,
            } => write!(
                f,
                "function `{name}` takes {expected} argument(s) but {found} were given"
            ),
            SemanticErrorKind::TypeMismatch { expected, found } => {
                write!(f, "expected {expected}, found {found}")?;
                no_implicit_conversion_note(f, expected, found)
            }
            SemanticErrorKind::UnknownType { name } => write!(f, "unknown type `{name}`"),
            SemanticErrorKind::UnsupportedType { name } => {
                write!(f, "generic type `{name}[...]` is not supported yet")
            }
            SemanticErrorKind::UnsupportedFeature { feature } => {
                write!(f, "{feature} is not supported yet")
            }
            SemanticErrorKind::InvalidTypeArguments { name, expected } => {
                write!(f, "`{name}` needs {expected}")
            }
            SemanticErrorKind::InvalidArrayLength => {
                write!(f, "an array length must be between 1 and 2147483647")
            }
            SemanticErrorKind::InvalidTensorDimension => {
                write!(f, "a tensor dimension must be between 1 and 2147483647")
            }
            SemanticErrorKind::TensorLiteralLength { expected, found } => write!(
                f,
                "this dimension of the tensor has {expected} element(s), but the literal has {found}"
            ),
            SemanticErrorKind::TensorShapeMismatch {
                operator,
                left,
                right,
            } => write!(
                f,
                "operator `{operator}` needs tensors of the same shape, found {left} and {right}"
            ),
            SemanticErrorKind::MatrixMultiplyShape { left, right } => {
                match (left, right) {
                    (Type::Tensor(a), Type::Tensor(b)) if a.len() == 2 && b.len() == 2 => write!(
                        f,
                        "cannot multiply {left} by {right}: the inner dimensions {} and {} differ",
                        a[1], b[0]
                    ),
                    _ => write!(
                        f,
                        "operator `@` needs two 2-dimensional tensors, found {left} and {right}"
                    ),
                }
            }
            SemanticErrorKind::InvalidTensorShapeArguments { function } => write!(
                f,
                "`{function}` needs its dimensions written as positive whole numbers, as in `{function}(2, 3)`"
            ),
            SemanticErrorKind::TensorTooLarge { elements, limit } => write!(
                f,
                "a tensor made here would have {elements} elements; the limit is {limit}"
            ),
            SemanticErrorKind::ExpectedTensor { found, needs } => {
                write!(f, "expected {needs}, found {found}")
            }
            SemanticErrorKind::EmptyArrayLiteral => write!(
                f,
                "an empty array is not supported; an array needs at least one element"
            ),
            SemanticErrorKind::InvalidElementType { found } => {
                write!(f, "cannot store {found} in an array")
            }
            SemanticErrorKind::NotIndexable { found } => {
                write!(f, "cannot index {found}; only arrays and tensors can be indexed")
            }
            SemanticErrorKind::IndexNotInteger { found } => {
                write!(f, "an index must be i32, found {found}")
            }
            SemanticErrorKind::ConstantIndexOutOfBounds { index, length } => write!(
                f,
                "index {index} is out of bounds for an array of length {length}"
            ),
            SemanticErrorKind::ExpectedArray { found } => {
                write!(f, "expected an array, a tensor or a String, found {found}")
            }
            SemanticErrorKind::NotConvertibleToText { found } => {
                write!(f, "{found} cannot be turned into text")
            }
            SemanticErrorKind::InvalidOperandType { operator, found } => {
                write!(f, "operator `{operator}` cannot be applied to {found}")
            }
            SemanticErrorKind::MismatchedOperands {
                operator,
                left,
                right,
            } => {
                write!(
                    f,
                    "operator `{operator}` cannot be applied to {left} and {right}"
                )?;
                no_implicit_conversion_note(f, left, right)
            }
            SemanticErrorKind::ConditionNotBool { found } => {
                write!(f, "a condition must be bool, found {found}")
            }
            SemanticErrorKind::NotIterable { found } => {
                write!(
                    f,
                    "cannot repeat over {found}; use a range such as `0..10`, an array, or a tensor"
                )
            }
            SemanticErrorKind::RangeBoundNotInteger { found } => {
                write!(f, "range bounds must be i32, found {found}")
            }
            SemanticErrorKind::ArgumentTypeMismatch {
                function,
                position,
                expected,
                found,
            } => {
                write!(
                    f,
                    "argument {position} of `{function}` should be {expected}, found {found}"
                )?;
                no_implicit_conversion_note(f, expected, found)
            }
            SemanticErrorKind::ReturnTypeMismatch { expected, found } => {
                write!(f, "function should return {expected}, found {found}")?;
                no_implicit_conversion_note(f, expected, found)
            }
            SemanticErrorKind::ReturnValueInVoidFunction => write!(
                f,
                "this function has no `returns` type, so it cannot return a value"
            ),
            SemanticErrorKind::MissingReturnValue { expected } => {
                write!(f, "`return` needs a value of type {expected}")
            }
            SemanticErrorKind::VoidValue => {
                write!(
                    f,
                    "this call returns nothing, so it cannot be used as a value"
                )
            }
            SemanticErrorKind::NotAValue { name } => {
                write!(
                    f,
                    "`{name}` is not a value; a function or module cannot be used here"
                )
            }
            SemanticErrorKind::ExpressionNotCallable { found } => {
                write!(f, "cannot call {found}; only functions can be called")
            }
            SemanticErrorKind::IntegerLiteralOutOfRange => {
                write!(f, "integer literal does not fit in i32")
            }
            SemanticErrorKind::FloatLiteralOutOfRange => {
                write!(f, "float literal does not fit in f32")
            }
        }
    }
}

impl fmt::Display for SemanticError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} at line {}, column {}",
            self.kind, self.span.start.line, self.span.start.column
        )
    }
}

impl std::error::Error for SemanticError {}

// i32 and f32 never convert to each other, so say so when they are confused.
fn no_implicit_conversion_note(f: &mut fmt::Formatter<'_>, a: &Type, b: &Type) -> fmt::Result {
    if matches!((a, b), (Type::I32, Type::F32) | (Type::F32, Type::I32)) {
        write!(f, " (there is no implicit conversion between i32 and f32)")
    } else {
        Ok(())
    }
}