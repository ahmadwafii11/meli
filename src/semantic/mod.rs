mod error;
mod resolver;
mod scope;

pub use error::{SemanticError, SemanticErrorKind};
pub use resolver::analyze;
pub use scope::{Symbol, SymbolKind};