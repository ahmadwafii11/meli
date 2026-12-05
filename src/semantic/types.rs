use std::fmt;

// The types known to the type checker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    I32,
    F32,
    Bool,
    String,
    Char,
    Unit, // The result of a function without `returns`. It is not a value.
    Range, // The value of a range such as `0..10`.
    Error, // A type that could not be determined because of an earlier error. It matches everything so one mistake is reported only once.
}

impl Type {
    pub fn is_numeric(self) -> bool {
        matches!(self, Type::I32 | Type::F32)
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Type::I32 => "i32",
            Type::F32 => "f32",
            Type::Bool => "bool",
            Type::String => "String",
            Type::Char => "char",
            Type::Unit => "nothing",
            Type::Range => "a range",
            Type::Error => "an unknown type",
        };

        write!(f, "{name}")
    }
}