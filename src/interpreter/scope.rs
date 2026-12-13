use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use super::value::Value;

use crate::ast::{FunctionDefinition, LambdaExpression};

#[derive(Clone)]
pub enum Binding<'a> {
    Value(Value), // Whether a variable may be assigned was already decided by the checker.

    // Functions are not values, so a function never outlives the scope it is defined in.
    // Holding that scope weakly avoids a reference cycle.
    Function {
        definition: &'a FunctionDefinition,
        scope: Weak<Scope<'a>>,
    },
    Module,
    Builtin(BuiltinFunction),
    Lambda(&'a LambdaExpression), // A lambda of the program, found again by the closures made from it.
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BuiltinFunction {
    Length,
    Text,
    Zeros,
    Ones,
    Transpose,
    Sum,
    Relu,
    Exp,
    Ask,
    ToI32,
    ToF32,
    ReadFile,
    WriteFile,
    AppendFile,
    FileExists,
    Append,
    Split,
    Join,
    Lines,
    ReadLines,
    WriteLines,
    Value(ValueFunction),
}

// The built-ins that work with Option, Result and List values.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ValueFunction {
    Present,
    Absent,
    Success,
    Failure,
    IsSome,
    IsNone,
    IsOk,
    IsFail,
    Unwrap,
    UnwrapOr,
    ErrorOf,
    TryToI32,
    TryToF32,
    TryAsk,
    TryReadFile,
    TryReadLines,
    TryWriteFile,
    TryAppendFile,
    TryWriteLines,
    First,
    Last,
    Pop,
    RemoveAt,
    TryRemoveAt,
    InsertAt,
    Contains,
    IndexOf,
    Slice,
    Sort,
    Reverse,
    Sorted,
    Reversed,
    Extend,
    SortBy,
    SortedBy,
    SortWith,
    SortedWith,
    Min,
    Max,
    Count,
    Unique,
    Map,
    Filter,
    Reduce,
    MinBy,
    MaxBy,
    ForEach,
    Any,
    All,
    FlatMap,
    ZipWith,
    Zip,
    Enumerate,
    Take,
    Drop,
}

// A run-time scope. 
// Scopes form a chain through `parent`, following the nesting of the source text (not the order of calls).
pub struct Scope<'a> {
    bindings: RefCell<HashMap<String, Binding<'a>>>,
    parent: Option<Rc<Scope<'a>>>,
}

impl<'a> Scope<'a> {
    pub fn new(parent: Option<Rc<Scope<'a>>>) -> Rc<Self> {
        Rc::new(Self {
            bindings: RefCell::new(HashMap::new()),
            parent,
        })
    }

    pub fn declare(&self, name: &str, binding: Binding<'a>) {
        self.bindings.borrow_mut().insert(name.to_string(), binding);
    }

    pub fn has_local(&self, name: &str) -> bool {
        self.bindings.borrow().contains_key(name)
    }

    pub fn get(&self, name: &str) -> Option<Binding<'a>> {
        if let Some(binding) = self.bindings.borrow().get(name) {
            return Some(binding.clone());
        }

        self.parent.as_ref()?.get(name)
    }

    // Remembers a lambda under its key, so that a closure (a value, with no lifetime of its own) can find the lambda again.
    pub fn register_lambda(&self, key: usize, lambda: &'a LambdaExpression) {
        self.bindings
            .borrow_mut()
            .insert(format!("<lambda {key}>"), Binding::Lambda(lambda));
    }

    pub fn get_lambda(&self, key: usize) -> Option<&'a LambdaExpression> {
        match self.bindings.borrow().get(&format!("<lambda {key}>")) {
            Some(Binding::Lambda(lambda)) => Some(lambda),
            _ => None,
        }
    }

    // The scope that holds the program's functions and constants: the one just below the scope of the built-ins.
    pub fn global(self: &Rc<Self>) -> Rc<Scope<'a>> {
        let mut current = self.clone();

        while let Some(parent) = current.parent.clone() {
            if parent.parent.is_none() {
                break;
            }

            current = parent;
        }

        current
    }

    // The definition of the function called `name`, skipping variables that hide it.
    pub fn get_function(&self, name: &str) -> Option<(&'a FunctionDefinition, Weak<Scope<'a>>)> {
        if let Some(Binding::Function { definition, scope }) = self.bindings.borrow().get(name) {
            return Some((definition, scope.clone()));
        }

        self.parent.as_ref()?.get_function(name)
    }

    // Gives `change` the stored value of a variable so it can be changed in place.
    // Returns None if there is no such variable.
    pub fn update<R>(&self, name: &str, change: impl FnOnce(&mut Value) -> R) -> Option<R> {
        if let Some(Binding::Value(value)) = self.bindings.borrow_mut().get_mut(name) {
            return Some(change(value));
        }

        self.parent.as_ref()?.update(name, change)
    }

    // Changes the value of an existing variable. 
    // Returns false if there is none.
    pub fn assign(&self, name: &str, new_value: Value) -> bool {
        if let Some(Binding::Value(value)) = self.bindings.borrow_mut().get_mut(name) {
            *value = new_value;
            return true;
        }

        match &self.parent {
            Some(parent) => parent.assign(name, new_value),
            None => false,
        }
    }
}