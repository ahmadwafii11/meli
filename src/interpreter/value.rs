use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    I32(i32),
    F32(f32),
    Bool(bool),
    String(String),
    Char(char),
    Range { start: i32, end: i32 },
    Unit, // The result of a function that returns nothing.
}

// Always shows a decimal point, so a float is never mistaken for an integer.
fn format_f32(value: f32) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }

    if value.is_infinite() {
        return if value > 0.0 { "inf" } else { "-inf" }.to_string();
    }

    let text = value.to_string();

    if text.contains('.') {
        text
    } else {
        format!("{text}.0")
    }
}

// The text `show` prints.
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::I32(value) => write!(f, "{value}"),
            Value::F32(value) => write!(f, "{}", format_f32(*value)),
            Value::Bool(value) => write!(f, "{value}"),
            Value::String(value) => write!(f, "{value}"),
            Value::Char(value) => write!(f, "{value}"),
            Value::Range { start, end } => write!(f, "{start}..{end}"),
            Value::Unit => Ok(()),
        }
    }
}