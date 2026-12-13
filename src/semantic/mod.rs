mod error;
mod resolver;
mod scope;
mod checker;
mod types;

pub use error::{SemanticError, SemanticErrorKind};
pub use resolver::analyze;
pub use scope::{Symbol, SymbolKind};
pub use checker::{check, check_types};
pub use types::{StructType, Type};