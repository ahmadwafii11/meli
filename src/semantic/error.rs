use std::fmt;

use super::types::Type;

use crate::span::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum SemanticErrorKind {
    UndefinedName { name: String },
    AlreadyDeclared { name: String, previous: Span },
    AssignToImmutable { name: String }, // `set` on a `let` variable, a parameter, or a loop variable.
    AssignToConstant { name: String },    
    CannotChangeCapturedVariable { name: String }, // value, which holds only a copy of it.
    UnknownField { type_name: String, field: String }, // The field is not part of the struct (or the position is not part of the tuple).
    TupleIndexOutOfRange { field: String, length: usize }, // `pair.5` on a tuple of two, or `pair.name` on a tuple.
    NoFields { found: Type }, // `x.field` where `x` is neither a struct nor a tuple.
    DuplicateFieldValue { field: String }, // `Point(x: 1, x: 2)`
    MissingFields { struct_name: String, fields: Vec<String> }, // `Point(x: 1)` without `y`.
    DuplicateFieldDeclaration { struct_name: String, field: String }, // `define struct` with the same field name twice.
    RecursiveStruct { name: String }, // A struct that holds itself, directly or through other structs.
    StructNotAtTopLevel, // `define struct` inside a function or a block.
    NotAStruct { name: String }, // `Point(x: 1)` where `Point` is not a struct.
    StructNeedsFieldNames { name: String }, // `Point(1, 2)`: a struct is built with field names.
    StructUsedAsValue { name: String }, // `let p be Point`: a struct name is not a value.
    AssignToNonVariable { name: String }, // `set` on a function or a module.
    ReturnOutsideFunction,
    BreakOutsideLoop,
    ContinueOutsideLoop,    
    OuterVariableInFunction { name: String }, // A function body uses a `let`/`var` declared outside the function.
    NotCallable { name: String },
    WrongArgumentCount { name: String, expected: usize, found: usize },
    
    // ---- type errors ----
    TypeMismatch { expected: Type, found: Type },
    UnknownType { name: String },

    // A generic type such as `Array[f32, 3]`.
    UnsupportedType { name: String }, 
    UnsupportedFeature { feature: &'static str },

    // `Array[...]` written with the wrong arguments.
    InvalidTypeArguments { name: String, expected: &'static str },
    InvalidArrayLength,

    InvalidTensorDimension, // A tensor dimension that is zero or larger than i32::MAX.
    TensorLiteralLength { expected: usize, found: usize }, // A tensor literal with the wrong number of elements in one dimension.
    TensorShapeMismatch { operator: &'static str, left: Type, right: Type }, // `+ - * /` on two tensors of different shapes.
    MatrixMultiplyShape { left: Type, right: Type }, // `@` on operands that are not 2-D tensors with matching inner dimensions.
    InvalidTensorShapeArguments { function: &'static str }, // `zeros` or `ones` called without dimensions written out as positive whole numbers.
    TensorTooLarge { elements: usize, limit: usize },
    ExpectedTensor { found: Type, needs: &'static str }, // An argument of a tensor function that is not a tensor (or f32) of the needed kind.
    NotConvertibleToText { found: Type }, // `text(x)` or `{x}` in a format string for a value that has no text form (a range).
    EmptyArrayLiteral,
    ExpectedList { found: Type }, // `append(xs, v)` where `xs` is not a List.
    NotMatchable { found: Type }, // `match` on something than an Option or a Result.
    PatternTypeMismatch { pattern: &'static str, found: Type }, // `case ok(x)` on an Option, and so on.
    StructPatternMismatch { name: String, found: Type }, // with another name.
    PatternArityMismatch { expected: usize, found: usize }, // `case (a, b, c)` for a tuple of two.
    DuplicatePatternBinding { name: String }, // `(a, a)`: one name bound twice by the same pattern.
    RefutablePattern, // `let some(x) be ...` or `repeat for each some(x) in ...`: the pattern may not fit.
    NonExhaustiveMatch { missing: Vec<&'static str> }, // A `match` that leaves a possibility out.
    UnreachableCase, // A `case` that can never run: it repeats an earlier one or follows `case _`.
    ExpectedKind {needs: &'static str, found: Type }, // A built-in that needs an Option, a Result or a List was given something else.
    NeedsKnownType { function: &'static str, example: &'static str }, // `none()` or `fail(...)` where no Option or Result type is known.

    // `pop(xs)` where `xs` is not the name of a `var`.
    PopTargetNotVariable,
    PopFromImmutable { name: String },

    // `remove_at`, `try_remove_at` or `insert_at` on something that is not a `var` list.
    MutationTargetNotVariable { function: &'static str },
    MutateImmutable { function: &'static str, name: String }, 
    NotComparableElements { found: Type }, //  // `contains`, `index_of` on a list whose elements cannot be compared.
    LambdaParameterNeedsType { name: String }, // A lambda parameter whose type is neither written nor given by the context.
    InvalidMappingFunction { element: Type, found: Type }, // `map` with something that is not a function of one element.
    InvalidFlatMapFunction { element: Type, found: Type }, // `flat_map` with something that is not a function of one element returning a List.
    InvalidZipFunction { first: Type, second: Type, found: Type }, // `zip` with something that is not a function of two elements returning a List.
    InvalidKeyFunction { function: &'static str, element: Type, found: Type }, // `sort_by` or `sorted_by` with something that is not a key function for the elements.
    NotSortableElements { found: Type }, // `sort` or `sorted` on a list whose elements have no order

    AppendTargetNotVariable, // `append(xs, v)` where `xs` is not the name of a `var`.
    AppendToImmutable { name: String },
    InvalidElementType { found: Type }, // An array of ranges, which are not stored.
    NotIndexable { found: Type }, 
    IndexNotInteger { found: Type },
    ConstantIndexOutOfBounds { index: i64, length: usize }, // A literal index that is certainly outside the array.
    ExpectedArray { found: Type },
    InvalidOperandType { operator: &'static str, found: Type },
    MismatchedOperands { operator: &'static str, left: Type, right: Type },
    ConditionNotBool { found: Type },
    NotIterable { found: Type },
    RangeBoundNotInteger { found: Type },
    ArgumentTypeMismatch { function: String, position: usize, expected: Type, found: Type },
    ReturnTypeMismatch { expected: Type, found: Type },
    ReturnValueInVoidFunction,
    MissingReturnValue { expected: Type },
    VoidValue, // A call to a function that returns nothing was used as a value.
    NotAValue { name: String }, // A function or module name was used where a value is needed.
    ExpressionNotCallable { found: Type },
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
            SemanticErrorKind::AlreadyDeclared { name, previous } => write!(f, "`{name}` is already declared in this scope (first declared at line {}, column {})", previous.start.line, previous.start.column),
            SemanticErrorKind::AssignToImmutable { name } => write!(f, "cannot assign to `{name}` because it is not declared with `var`"),
            SemanticErrorKind::CannotChangeCapturedVariable { name } => write!(f, "cannot change `{name}` inside a function value: it was declared outside and the function only holds a copy of it"),
            SemanticErrorKind::UnknownField { type_name, field } => write!(f, "`{type_name}` has no field `{field}`"),
            SemanticErrorKind::TupleIndexOutOfRange { field, length } => write!(f, "a tuple of {length} has the positions 0 to {}, so `.{field}` is not one of them", length - 1),
            SemanticErrorKind::NoFields { found } => write!(f, "a value of type {found} has no fields"),
            SemanticErrorKind::DuplicateFieldValue { field } => write!(f, "the field `{field}` is given more than once"),
            SemanticErrorKind::MissingFields {
                struct_name,
                fields,
            } => write!(
                f,
                "`{struct_name}` needs a value for {}",
                fields
                    .iter()
                    .map(|name| format!("`{name}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            SemanticErrorKind::DuplicateFieldDeclaration { struct_name, field } => write!(f, "`{struct_name}` declares the field `{field}` twice"),
            SemanticErrorKind::RecursiveStruct { name } => write!(f, "the struct `{name}` contains itself, directly or through another struct"),
            SemanticErrorKind::StructNotAtTopLevel => write!(f, "a struct can only be defined at the top level of the program"),
            SemanticErrorKind::NotAStruct { name } => write!(f, "`{name}` is not a struct, so it cannot be built with field names"),
            SemanticErrorKind::StructNeedsFieldNames { name } => write!(f, "build the struct `{name}` with field names, such as `{name}(field: value)`"),
            SemanticErrorKind::StructUsedAsValue { name } => write!(f, "`{name}` is a struct, not a value; build one with `{name}(field: value)`"),
            SemanticErrorKind::AssignToConstant { name } => write!(f, "cannot assign to constant `{name}`"),
            SemanticErrorKind::AssignToNonVariable { name } => write!(f, "cannot assign to `{name}` because it is not a variable"),
            SemanticErrorKind::ReturnOutsideFunction => write!(f, "`return` is only allowed inside a function"),
            SemanticErrorKind::BreakOutsideLoop => write!(f, "`break` is only allowed inside a loop"),
            SemanticErrorKind::ContinueOutsideLoop => write!(f, "`continue` is only allowed inside a loop"),
            SemanticErrorKind::OuterVariableInFunction { name } => write!(f, "variable `{name}` is declared outside this function and cannot be used here"),
            SemanticErrorKind::NotCallable { name } => write!(f, "`{name}` is not a function"),
            SemanticErrorKind::WrongArgumentCount {name, expected, found } => write!(f, "function `{name}` takes {expected} argument(s) but {found} were given"),
            SemanticErrorKind::TypeMismatch { expected, found } => {write!(f, "expected {expected}, found {found}") ?; no_implicit_conversion_note(f, expected, found)}
            SemanticErrorKind::UnknownType { name } => write!(f, "unknown type `{name}`"),
            SemanticErrorKind::UnsupportedType { name } => write!(f, "generic type `{name}[...]` is not supported yet"),
            SemanticErrorKind::UnsupportedFeature { feature } => write!(f, "{feature} is not supported yet"),
            SemanticErrorKind::InvalidTypeArguments { name, expected } => write!(f, "`{name}` needs {expected}"),
            SemanticErrorKind::InvalidArrayLength => write!(f, "an array length must be between 1 and 2147483647"),
            SemanticErrorKind::InvalidTensorDimension => write!(f, "a tensor dimension must be between 1 and 2147483647"),
            SemanticErrorKind::TensorLiteralLength { expected, found } => write!(f, "this dimension of the tensor has {expected} element(s), but the literal has {found}"),
            SemanticErrorKind::TensorShapeMismatch {operator, left, right } => write!(f, "operator `{operator}` needs tensors of the same shape, found {left} and {right}"),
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
            SemanticErrorKind::InvalidTensorShapeArguments { function } => write!(f, "`{function}` needs its dimensions written as positive whole numbers, as in `{function}(2, 3)`"),
            SemanticErrorKind::TensorTooLarge { elements, limit } => write!(f, "a tensor made here would have {elements} elements; the limit is {limit}"),
            SemanticErrorKind::ExpectedTensor { found, needs } => write!(f, "expected {needs}, found {found}"),
            SemanticErrorKind::NotMatchable { found } => write!(f, "cannot match on {found}; `match` works on an Option or a Result"),
            SemanticErrorKind::PatternTypeMismatch { pattern, found } => write!(f, "the pattern `{pattern}` does not fit {found}"),
            SemanticErrorKind::StructPatternMismatch { name, found } =>  write!(f, "the pattern `{name}(...)` does not fit {found}"),
            SemanticErrorKind::PatternArityMismatch { expected, found } => write!(f, "this pattern has {found} parts but the tuple has {expected}"),
            SemanticErrorKind::DuplicatePatternBinding { name } => write!(f, "the name `{name}` is bound more than once in this pattern"),
            SemanticErrorKind::RefutablePattern => write!(f, "this pattern may not fit every value; use `match` for patterns such as `some(x)` or `none`"),
            SemanticErrorKind::NonExhaustiveMatch { missing } => {
                let list: Vec<String> = missing
                    .iter()
                    .filter(|m| **m != "_")
                    .map(|m| format!("`case {m}:`"))
                    .collect();

                if list.is_empty() {
                    write!(
                        f,
                        "this match does not cover every possibility; add `case _:`"
                    )
                } else {
                    write!(
                        f,
                        "this match does not cover every possibility; add {} or `case _:`",
                        list.join(" and ")
                    )
                }
            }
            SemanticErrorKind::UnreachableCase => write!(f, "this case can never run because an earlier case already covers it"),
            SemanticErrorKind::ExpectedKind { needs, found } => write!(f, "expected {needs}, found {found}"),
            SemanticErrorKind::NeedsKnownType { function, example } => write!(f, "`{function}` needs a known type; give it one where it is used, as in `{example}`"),
            SemanticErrorKind::MutationTargetNotVariable { function } => write!(f, "`{function}` needs a `var` list as its first argument, as in `{function}(xs, ...)` or {function}(rows[0], ...)"),
            SemanticErrorKind::MutateImmutable { function, name } => write!(f, "cannot use `{function}` in `{name}` because it is not a variable declared with `var`"),
            SemanticErrorKind::LambdaParameterNeedsType { name } => write!(f, "the type of `{name}` is not known here; write it, as in `function({name}: i32) -> ...`"),
            SemanticErrorKind::InvalidMappingFunction { element, found } => write!(f, "`map` needs a function of one {element}, such as `Function[{element} -> ...]`, but found {found}"),
            SemanticErrorKind::InvalidFlatMapFunction { element, found } => write!(f, "`flat_map` needs a function of one {element} that returns a List, such as `Function[{element} -> List[...]]`, but found {found}"),
            SemanticErrorKind::InvalidZipFunction { first, second, found } => write!(f, "`zip_with` needs a function of one {first} and one {second}, such as `Function[{first}, {second} -> ...]`, but found {found}"),
            SemanticErrorKind::InvalidKeyFunction {function, element, found} => write!(f, "`{function}` needs a function from {element} to i32, f32, String or char, but found {found}"),
            SemanticErrorKind::NotSortableElements { found } => write!(f, "the elements of {found} cannot be sorted; `sort` needs i32, f32, String or char"),
            SemanticErrorKind::NotComparableElements { found } => write!(f, "the elements of {found} cannot be compared with `is equal to`"),
            SemanticErrorKind::PopTargetNotVariable => write!(f, "`pop` needs the name of a `var` list, as in `pop(xs)`"),
            SemanticErrorKind::PopFromImmutable { name } => write!(f, "cannot pop from `{name}` because it is not a variable declared with `var`"),
            SemanticErrorKind::ExpectedList { found } => write!(f, "`append` needs a List, found {found}"),
            SemanticErrorKind::AppendTargetNotVariable => write!(f, "`append` needs the name of a `var` list as its first argument, as in `append(xs, 1)`"),
            SemanticErrorKind::AppendToImmutable { name } => write!(f, "cannot append to `{name}` because it is not a variable declared with `var`"),
            SemanticErrorKind::EmptyArrayLiteral => write!(f, "an empty array is not supported; an array needs at least one element"),
            SemanticErrorKind::InvalidElementType { found } => write!(f, "cannot store {found} in an array"),
            SemanticErrorKind::NotIndexable { found } => write!(f, "cannot index {found}; only arrays, lists and tensors can be indexed"),
            SemanticErrorKind::IndexNotInteger { found } => write!(f, "an index must be i32, found {found}"),
            SemanticErrorKind::ConstantIndexOutOfBounds { index, length } => write!(f, "index {index} is out of bounds for an array of length {length}"),
            SemanticErrorKind::ExpectedArray { found } => write!(f, "expected an array, a list, a tensor or a String, found {found}"),
            SemanticErrorKind::NotConvertibleToText { found } => write!(f, "{found} cannot be turned into text"),
            SemanticErrorKind::InvalidOperandType { operator, found } => write!(f, "operator `{operator}` cannot be applied to {found}"),
            SemanticErrorKind::MismatchedOperands {operator, left, right } => {write!(f, "operator `{operator}` cannot be applied to {left} and {right}")?; no_implicit_conversion_note(f, left, right)}
            SemanticErrorKind::ConditionNotBool { found } => write!(f, "a condition must be bool, found {found}"),
            SemanticErrorKind::NotIterable { found } => write!(f, "cannot repeat over {found}; use a range such as `0..10`, an array, a list, or a tensor"),
            SemanticErrorKind::RangeBoundNotInteger { found } => write!(f, "range bounds must be i32, found {found}"),
            SemanticErrorKind::ArgumentTypeMismatch {function, position, expected, found} => {write!(f, "argument {position} of `{function}` should be {expected}, found {found}")?; no_implicit_conversion_note(f, expected, found)}
            SemanticErrorKind::ReturnTypeMismatch { expected, found } => {write!(f, "function should return {expected}, found {found}")?; no_implicit_conversion_note(f, expected, found)}
            SemanticErrorKind::ReturnValueInVoidFunction => write!(f, "this function has no `returns` type, so it cannot return a value"),
            SemanticErrorKind::MissingReturnValue { expected } => write!(f, "`return` needs a value of type {expected}"),
            SemanticErrorKind::VoidValue => write!(f, "this call returns nothing, so it cannot be used as a value"),
            SemanticErrorKind::NotAValue { name } => write!(f, "`{name}` is not a value; a function or module cannot be used here"),
            SemanticErrorKind::ExpressionNotCallable { found } => write!(f, "cannot call {found}; only functions can be called"),
            SemanticErrorKind::IntegerLiteralOutOfRange => write!(f, "integer literal does not fit in i32"),
            SemanticErrorKind::FloatLiteralOutOfRange => write!(f, "float literal does not fit in f32"),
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