use std::collections::HashMap;

use crate::span::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    Variable { mutable: bool }, // `let` and `var` variables, parameters, and loop variables.
    Constant, // `define NAME as ...`
    Function { arity: usize },
    VariadicFunction, // A built-in that takes one or more arguments (`zeros(2, 3)`); its checker counts them.
    Module, // Introduced by `use`.
    Struct,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Symbol {
    pub kind: SymbolKind,
    pub span: Span, // Where the name was declared.
}

impl Symbol {
    // The built-in functions are declared with an empty span; 
    // no name written in a program has one.
    pub fn is_builtin(&self) -> bool {
        self.span.start == self.span.end
    }
}

struct Scope<S> {
    symbols: HashMap<String, S>,
    function_boundary: bool, // True for the scope of a function body. Variables outside it are not visible.
}

pub struct Lookup<S> {
    pub symbol: S,
    pub crossed_function: bool, // The search left a function body to find the symbol.
    pub depth: usize, // The index of the scope that holds the symbol; the outermost scope is 0.
}

// A stack of scopes holding symbols of type `S`. 
// The name resolver stores `Symbol`; the type checker stores its own entries.
pub struct ScopeStack<S> {
    scopes: Vec<Scope<S>>,
}

impl<S: Clone> ScopeStack<S> {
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
    pub fn declare(&mut self, name: &str, symbol: S) -> Result<(), S> {
        let scope = self.scopes.last_mut().expect("no active scope");

        if let Some(previous) = scope.symbols.get(name) {
            return Err(previous.clone());
        }

        scope.symbols.insert(name.to_string(), symbol);

        Ok(())
    }

    // How many scopes are open; the next scope pushed gets this index.
    pub fn depth(&self) -> usize {
        self.scopes.len()
    }

    pub fn get_in_current(&self, name: &str) -> Option<S> {
        self.scopes.last()?.symbols.get(name).cloned()
    }

    // Searches from the innermost scope outwards.
    pub fn lookup(&self, name: &str) -> Option<Lookup<S>> {
        let mut crossed_function = false;

        for (depth, scope) in self.scopes.iter().enumerate().rev() {
            if let Some(symbol) = scope.symbols.get(name) {
                return Some(Lookup {
                    symbol: symbol.clone(),
                    crossed_function,
                    depth,
                });
            }

            if scope.function_boundary {
                crossed_function = true;
            }
        }

        None
    }
}

impl<S: Clone> Default for ScopeStack<S> {
    fn default() -> Self {
        Self::new()
    }
}