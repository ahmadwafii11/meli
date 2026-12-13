use std::fmt;
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    I32(i32),
    F32(f32),
    Bool(bool),
    String(String),
    Char(char),
    Range { start: i32, end: i32 },
    Array(Rc<Vec<Value>>), // Arrays behave like values: giving an array to another variable copies it. The copy is delayed until one of them changes (`Rc::make_mut`).
    Option(Option<Box<Value>>), // `Option[T]`: `some(x)` or `none()`.
    Result(Result<Box<Value>, String>), // `Result[T]`: `ok(x)`, or `fail(message)`.
    Function(String), // A named function used as a value. Functions are all defined at the top level, so the name is enough to find the definition again.
    Tuple(Rc<Vec<Value>>), // `(1, "a")`: copied on change like an array.
    Struct(Rc<StructValue>), // `Point(x: 1.0, y: 2.0)`, with the fields in the order of the definition.
    Closure(Rc<Closure>), // A lambda together with the values of the variables it uses from around it.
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

// How a value looks inside an array: text is quoted so `["a", "b"]` is not `[a, b]`.
fn format_element(value: &Value) -> String {
    match value {
        Value::String(text) => format!("{text:?}"),
        Value::Char(ch) => format!("{ch:?}"),
        other => other.to_string(),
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
            Value::Array(items) => {
                let parts: Vec<String> = items.iter().map(format_element).collect();

                write!(f, "[{}]", parts.join(", "))
            }
            Value::Option(Some(value)) => write!(f, "some({})", format_element(value)),
            Value::Option(None) => write!(f, "none"),
            Value::Result(Ok(value)) => write!(f, "ok({})", format_element(value)),
            Value::Result(Err(message)) => write!(f, "fail({message:?})"),
            Value::Closure(closure) => match &closure.name {
                Some(name) => write!(f, "<lambda {name}>"),
                None => write!(f, "<lambda>"),
            },
            Value::Function(name) => write!(f, "<function {name}>"),
             Value::Tuple(items) => {
                let parts: Vec<String> = items.iter().map(format_element).collect();

                write!(f, "({})", parts.join(", "))
            }
            Value::Struct(value) => {
                let parts: Vec<String> = value
                    .fields
                    .iter()
                    .map(|(name, field)| format!("{name}: {}", format_element(field)))
                    .collect();

                write!(f, "{}({})", value.name, parts.join(", "))
            }
            Value::Unit => Ok(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StructValue {
    pub name: String,
    pub fields: Vec<(String, Value)>,
}

// `function(n) -> n + limit`: the lambda and a copy of each outer variable it mentions, taken when the lambda was evaluated. 
// Later changes to those variables do not reach it.
#[derive(Debug, Clone, PartialEq)]
pub struct Closure {
    pub lambda: usize, // Identifies the lambda in the program (the address of its node); the global scope keeps the node itself, see `Scope::register_lambda`.
    pub name: Option<String>, // `function fact(n) ...`: the name the body uses to call itself.
    pub captured: Vec<(String, Value)>,
}