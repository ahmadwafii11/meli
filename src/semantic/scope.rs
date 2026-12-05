use std::collections::HashMap;

use crate::span::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    Variable { mutable: bool }, // `let` and `var` variables, parameters, and loop variables.
    Constant, // `define NAME as ...`
    Function { arity: usize },
    Module, // Introduced by `use`.
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Symbol {
    pub kind: SymbolKind,
    pub span: Span, // Where the name was declared.
}

struct Scope {
    symbols: HashMap<String, Symbol>,
    function_boundary: bool, // True for the scope of a function body. Variables outside it are not visible.
}

pub struct Lookup {
    pub symbol: Symbol,
    pub crossed_function: bool, // The search left a function body to find the symbol.
}

pub struct ScopeStack {
    scopes: Vec<Scope>,
}

impl ScopeStack {
    pub fn new() -> Self {
        Self { scopes: Vec::new() }
    }

    pub fn push(&mut self, function_boundary: bool) {
        self.scopes.push(Scope {
            symbols: HashMap::new(),
            function_boundary,
        });
    }

    pub fn pop(&mut self) {
        self.scopes.pop();
    }

    // Declares a name in the innermost scope.
    // Returns the earlier declaration when the name is already taken there.
    pub fn declare(&mut self, name: &str, symbol: Symbol) -> Result<(), Symbol> {
        let scope = self.scopes.last_mut().expect("no active scope");

        if let Some(previous) = scope.symbols.get(name) {
            return Err(*previous);
        }

        scope.symbols.insert(name.to_string(), symbol);

        Ok(())
    }

    pub fn get_in_current(&self, name: &str) -> Option<Symbol> {
        self.scopes.last()?.symbols.get(name).copied()
    }

    // Searches from the innermost scope outwards.
    pub fn lookup(&self, name: &str) -> Option<Lookup> {
        let mut crossed_function = false;

        for scope in self.scopes.iter().rev() {
            if let Some(symbol) = scope.symbols.get(name) {
                return Some(Lookup {
                    symbol: *symbol,
                    crossed_function,
                });
            }

            if scope.function_boundary {
                crossed_function = true;
            }
        }

        None
    }
}

impl Default for ScopeStack {
    fn default() -> Self {
        Self::new()
    }
}