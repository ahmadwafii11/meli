use std::fmt::{self};

// The types known to the type checker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    I32,
    F32,
    Bool,
    String,
    Char,
    Array(Box<Type>, usize), // `Array[T, N]`: exactly N values of type T. The length is part of the type.
    Tensor(Vec<usize>), // `Tensor[f32, d1, d2, ...]`: f32 values in a rectangular shape. The shape is part of the type, so shape errors ar found before the program runs.
    List(Box<Type>), // `List[T]`: any number of values of type T. The length is not part of the type.
    Option(Box<Type>), // `Option[]`: a value of type T, or nothing.
    Result(Box<Type>), // `Result[T]`: a value of type T, or a failure with a message (a String).
    Unit, // The result of a function without `returns`. It is not a value.
    Range, // The value of a range such as `0..10`.
    Function(Vec<Type>, Box<Type>), // `Function[A, B -> R`: a named function used as a value.
    Error, // A type that could not be determined because of an earlier error. It matches everything so one mistake is reported only once.
}

impl Type {
    pub fn is_numeric(&self) -> bool {
        matches!(self, Type::I32 | Type::F32)
    }

    pub fn is_error(&self) -> bool {
        matches!(self, Type::Error)
    }

    // True when a value of type `other` can be used where `self` is expected.
    // Types must be identical, except that an unknown type (after an earlier error) matches anything, also inside an array type.
    pub fn matches(&self, other: &Type) -> bool {
        match (self, other) {
            (Type::Error, _) | (_, Type::Error) => true,
            (Type::Array(a, n), Type::Array(b, m)) => n == m && a.matches(b),
            (Type::List(a), Type::List(b)) => a.matches(b),
            (Type::Tensor(a), Type::Tensor(b)) => a == b,
            (Type::Function(a, ra), Type::Function(b, rb)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.matches(y) && ra.matches(rb))
            }
            (a, b) => a == b,
        }
    }

    // Whether `is equal to` can compare two values of this type.
    pub fn is_comparable(&self) -> bool {
        match self {
            Type::I32 | Type::F32 | Type::Bool | Type::String | Type::Char | Type::Error => true,
            Type::Array(element, _) | Type::List(element) | Type::Option(element) | Type::Result(element)  => element.is_comparable(),
            Type::Tensor(_) => true,
            Type::Unit | Type::Range | Type::Function(..) => false,
        }
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::I32 => write!(f, "i32"),
            Type::F32 => write!(f, "f32"),
            Type::Bool => write!(f, "bool"),
            Type::String => write!(f, "String"),
            Type::Char => write!(f, "char"),
            Type::Array(element, length) => write!(f, "Array[{element}, {length}]"),
            Type::List(element) => write!(f, "List[{element}]"),
            Type::Option(inner) => write!(f, "Option[{inner}]"),
            Type::Result(inner) => write!(f, "Result[{inner}]"),
            Type::Tensor(shape) => {
                write!(f, "Tensor[f32")?;

                for dimension in shape {
                    write!(f, ", {dimension}")?;
                }

                write!(f, "]")
            }
            Type::Function(parameters, result) => {
                let parameters: Vec<String> = parameters.iter().map(|p| p.to_string()).collect();

                write!(f, "Function[{} -> {result}]", parameters.join(", "))
            }
            Type::Unit => write!(f, "nothing"),
            Type::Range => write!(f, "a range"),
            Type::Error => write!(f, "an unknown type"),
        }
    }
}