use std::collections::HashMap;
use std::rc::Rc;

use super::error::{SemanticError, SemanticErrorKind};
use super::resolver::analyze;
use super::scope::ScopeStack;
use super::types::{StructType, Type};

use crate::ast::*;
use crate::span::Span;

// Runs name resolution and, only if it finds no error, type checking.
// Types of unresolved names would be meaningless.
pub fn check(program: &Program) -> Result<(), Vec<SemanticError>> {
    analyze(program)?;
    check_types(program)
}

// Type checking alone. 
// It expects names to be valid;  a name it cannot find is skipped silently (see `check` for the full pipeline).
pub fn check_types(program: &Program) -> Result<(), Vec<SemanticError>> {
    let mut checker = Checker {
        scopes: ScopeStack::new(),
        errors: Vec::new(),
        return_type: None,
        structs: HashMap::new(),
        struct_definitions: HashMap::new(),
        resolving: Vec::new(),
    };

    // Structs are known everywhere in the program, whatever their order.
    for statement in &program.statements {
        if let Statement::StructDefinition(definition) = statement {
            checker
                .struct_definitions
                .entry(definition.name.name.clone())
                .or_insert_with(|| definition.clone());
        }
    }

    for statement in &program.statements {
        if let Statement::StructDefinition(definition) = statement {
            checker.resolve_struct(&definition.name.name);
        }
    }

    // Built-in functions sit in a scope of their own, outside the program's.
    checker.scopes.push(false);
    for (name, builtin) in [
        ("length", Builtin::Length),
        ("text", Builtin::Text),
        ("zeros", Builtin::Zeros),
        ("ones", Builtin::Ones),
        ("transpose", Builtin::Transpose),
        ("sum", Builtin::Sum),
        ("relu", Builtin::Relu),
        ("exp", Builtin::Exp),
        ("ask", Builtin::Ask),
        ("to_i32", Builtin::ToI32),
        ("to_f32", Builtin::ToF32),
        ("read_file", Builtin::ReadFile),
        ("write_file", Builtin::WriteFile),
        ("append_file", Builtin::AppendFile),
        ("file_exists", Builtin::FileExists),
        ("append", Builtin::Append),
        ("split", Builtin::Split),
        ("join", Builtin::Join),
        ("lines", Builtin::Lines),
        ("read_lines", Builtin::ReadLines),
        ("write_lines", Builtin::WriteLines),
    ] {
        checker.declare(name, Entry::Builtin(builtin));
    }

    for (name, function) in VALUE_FUNCTIONS {
        checker.declare(name, Entry::Builtin(Builtin::Value(function)));
    }

    checker.scopes.push(false);
    checker.check_statements(&program.statements);
    checker.scopes.pop();
    checker.scopes.pop();

    if checker.errors.is_empty() {
        Ok(())
    } else {
        let mut errors = checker.errors;

        errors.sort_by_key(|error| error.span.start.offset);

        Err(errors)
    }
}

// The built-ins that work with Option, Result and List values.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ValueFunction {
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

const VALUE_FUNCTIONS: [(&str, ValueFunction); 55] = [
    ("some", ValueFunction::Present),
    ("none", ValueFunction::Absent),
    ("ok", ValueFunction::Success),
    ("fail", ValueFunction::Failure),
    ("is_some", ValueFunction::IsSome),
    ("is_none", ValueFunction::IsNone),
    ("is_ok", ValueFunction::IsOk),
    ("is_fail", ValueFunction::IsFail),
    ("unwrap", ValueFunction::Unwrap),
    ("unwrap_or", ValueFunction::UnwrapOr),
    ("error_of", ValueFunction::ErrorOf),
    ("try_to_i32", ValueFunction::TryToI32),
    ("try_to_f32", ValueFunction::TryToF32),
    ("try_ask", ValueFunction::TryAsk),
    ("try_read_file", ValueFunction::TryReadFile),
    ("try_read_lines", ValueFunction::TryReadLines),
    ("try_write_file", ValueFunction::TryWriteFile),
    ("try_append_file", ValueFunction::TryAppendFile),
    ("try_write_lines", ValueFunction::TryWriteLines),
    ("first", ValueFunction::First),
    ("last", ValueFunction::Last),
    ("pop", ValueFunction::Pop),
    ("remove_at", ValueFunction::RemoveAt),
    ("try_remove_at", ValueFunction::TryRemoveAt),
    ("insert_at", ValueFunction::InsertAt),
    ("contains", ValueFunction::Contains),
    ("index_of", ValueFunction::IndexOf),
    ("slice", ValueFunction::Slice),
    ("sort", ValueFunction::Sort),
    ("reverse", ValueFunction::Reverse),
    ("sorted", ValueFunction::Sorted),
    ("reversed", ValueFunction::Reversed),
    ("extend", ValueFunction::Extend),
    ("sort_by", ValueFunction::SortBy),
    ("sorted_by", ValueFunction::SortedBy),
    ("sort_with", ValueFunction::SortWith),
    ("sorted_with", ValueFunction::SortedWith),
    ("min", ValueFunction::Min),
    ("max", ValueFunction::Max),
    ("count", ValueFunction::Count),
    ("unique", ValueFunction::Unique),
    ("map", ValueFunction::Map),
    ("filter", ValueFunction::Filter),
    ("reduce", ValueFunction::Reduce),
    ("min_by", ValueFunction::MinBy),
    ("max_by", ValueFunction::MaxBy),
    ("for_each", ValueFunction::ForEach),
    ("any", ValueFunction::Any),
    ("all", ValueFunction::All),
    ("flat_map", ValueFunction::FlatMap),
    ("zip_with", ValueFunction::ZipWith),
    ("zip", ValueFunction::Zip),
    ("enumerate", ValueFunction::Enumerate),
    ("take", ValueFunction::Take),
    ("drop", ValueFunction::Drop),
];

impl ValueFunction {
    // The two that cannot find their type from their arguments.
    fn name(self) -> &'static str {
        match self {
            ValueFunction::Failure => "fail(...)",
            _ => "none()",
        }
    }

    fn example(self) -> &'static str {
        match self {
            ValueFunction::Failure => "let r: Result[i32] be fail(\"message\")",
            _ => "let x: Option[i32] be none()",
        }
    }
}

#[derive(Clone)]
enum Builtin {
    Value(ValueFunction), // `some`, `none`, `ok`, `fail`, `unwrap`, `try_to_i32`, `first`, `pop` and the like.
    Length, // `length(xs)`: the number of elements of an array or the first dimension of a tensor.
    Text, // `text(x)`: the text `show` would print for x, as a String.
    Zeros, // `zeros(2, 3)` and `ones(2, 3)`: a tensor of that shape. The dimensions must be written as integers so that the shape is known before the program runs.
    Ones,
    Transpose, // `transpose(t)`: a 2-D tensor with rows and columns swapped.
    Sum, // `sum(t)`: the sum of all elements, as an f32.
    Relu, // `relu(x)` and `exp(x)`: on an f32, or on every element of a tensor.
    Exp,
    Ask, // `ask(prompt)`: one line typed by the user, as a String.
    ToI32, // `to_i32(s)` and `to_f32(s)`: a number read from text.
    ToF32,

    // `read_file(path)`, `write_file(path, text)`, `append_file(path, text)`, `file_exists(path)`.
    ReadFile,
    WriteFile,
    AppendFile,
    FileExists,

    Append, // `append(xs, v)`: adds to the end of a `var` List.

    // `split(s, separator)`, `join(list, separator)`, `lines(s)`.
    Split,
    Join,
    Lines,

    // `read_lines(path)` and `write_lines(path, list)`.
    ReadLines,
    WriteLines,
}

pub const MAX_CREATED_TENSOR_ELEMENTS: usize = 1 << 20; // The most elements a tensor made by `zeros` or `ones` may have.

#[derive(Clone)]
enum Entry {
    Value(Type),
    Function { params: Vec<Type>, ret: Type },
    Builtin(Builtin),
    Module,
}

struct Checker {
    scopes: ScopeStack<Entry>,
    errors: Vec<SemanticError>,
    return_type: Option<Type>, // The declared return type of the function being checked.
    structs: HashMap<String, Rc<StructType>>, // The structs of the program, once their field types are resolved.
    struct_definitions: HashMap<String, StructDefinition>,
    resolving: Vec<String>, // The structs being resolved right now; meeting one again means it contains itself.
}

impl Checker {
    // The type of a struct by name, resolving its fields the first time.
    fn resolve_struct(&mut self, name: &str) -> Option<Type> {
        if let Some(info) = self.structs.get(name) {
            return Some(Type::Struct(Rc::clone(info)));
        }

        let definition = self.struct_definitions.get(name)?.clone();

        if self.resolving.iter().any(|open| open == name) {
            self.error(
                SemanticErrorKind::RecursiveStruct {
                    name: name.to_string(),
                },
                definition.name.span,
            );

            return Some(Type::Error);
        }

        self.resolving.push(name.to_string());

        let mut fields: Vec<(String, Type)> = Vec::new();

        for field in &definition.fields {
            if fields.iter().any(|(known, _)| *known == field.name.name) {
                self.error(
                    SemanticErrorKind::DuplicateFieldDeclaration {
                        struct_name: name.to_string(),
                        field: field.name.name.clone(),
                    },
                    field.name.span,
                );

                continue;
            }

            let ty = self.resolve_type(&field.type_annotation);

            fields.push((field.name.name.clone(), ty));
        }

        self.resolving.pop();

        let info = Rc::new(StructType {
            name: name.to_string(),
            fields,
        });

        self.structs.insert(name.to_string(), Rc::clone(&info));

        Some(Type::Struct(info))
    }

    // `value.field`: the type of a field of a struct, or of a position of a tuple.
    fn field_type(&mut self, container: Type, field: &Identifier) -> Type {
        match container {
            Type::Struct(info) => match info.fields.iter().find(|(name, _)| *name == field.name) {
                Some((_, ty)) => ty.clone(),
                None => {
                    self.error(
                        SemanticErrorKind::UnknownField {
                            type_name: info.name.clone(),
                            field: field.name.clone(),
                        },
                        field.span,
                    );

                    Type::Error
                }
            },
            Type::Tuple(elements) => match field.name.parse::<usize>() {
                Ok(position) if position < elements.len() => elements[position].clone(),
                _ => {
                    self.error(
                        SemanticErrorKind::TupleIndexOutOfRange {
                            field: field.name.clone(),
                            length: elements.len(),
                        },
                        field.span,
                    );

                    Type::Error
                }
            },
            Type::Error => Type::Error,
            other => {
                self.error(SemanticErrorKind::NoFields { found: other }, field.span);

                Type::Error
            }
        }
    }

    // `Point(x: 1.0, y: 2.0)`
    fn check_struct_literal(&mut self, node: &StructLiteral) -> Type {
        let Some(Type::Struct(info)) = self.resolve_struct(&node.name.name) else {
            // Not a struct: name resolution has said so. Still look inside the values.
            for field in &node.fields {
                self.value_type(&field.value);
            }

            return Type::Error;
        };

        let mut given: Vec<&str> = Vec::new();

        for field in &node.fields {
            let expected = info
                .fields
                .iter()
                .find(|(name, _)| *name == field.name.name)
                .map(|(_, ty)| ty.clone());

            if given.contains(&field.name.name.as_str()) {
                self.error(
                    SemanticErrorKind::DuplicateFieldValue {
                        field: field.name.name.clone(),
                    },
                    field.name.span,
                );
                self.value_type(&field.value);

                continue;
            }

            given.push(&field.name.name);

            match expected {
                Some(expected) => {
                    let found = self.check_against(&field.value, &expected);

                    self.expect(&expected, &found, field.value.span());
                }
                None => {
                    self.error(
                        SemanticErrorKind::UnknownField {
                            type_name: info.name.clone(),
                            field: field.name.name.clone(),
                        },
                        field.name.span,
                    );
                    self.value_type(&field.value);
                }
            }
        }

        let missing: Vec<String> = info
            .fields
            .iter()
            .filter(|(name, _)| !given.contains(&name.as_str()))
            .map(|(name, _)| name.clone())
            .collect();

        if !missing.is_empty() {
            self.error(
                SemanticErrorKind::MissingFields {
                    struct_name: info.name.clone(),
                    fields: missing,
                },
                node.span,
            );
        }

        Type::Struct(info)
    }

    fn error(&mut self, kind: SemanticErrorKind, span: Span) {
        self.errors.push(SemanticError::new(kind, span));
    }

    fn declare(&mut self, name: &str, entry: Entry) {
        // Duplicates were already reported by name resolution.
        let _ = self.scopes.declare(name, entry);
    }

    fn in_scope(&mut self, function_boundary: bool, body: impl FnOnce(&mut Self)) {
        self.scopes.push(function_boundary);
        body(self);
        self.scopes.pop();
    }

    // Reports a mismatch unless the types agree or one is already an error.
    fn expect(&mut self, expected: &Type, found: &Type, span: Span) {
        if !expected.matches(found) {
            self.error(
                SemanticErrorKind::TypeMismatch {
                    expected: expected.clone(),
                    found: found.clone(),
                },
                span,
            );
        }
    }

    fn resolve_type(&mut self, type_expression: &TypeExpression) -> Type {
        match type_expression {
            TypeExpression::Named(named) => match named.name.as_str() {
                "i32" => Type::I32,
                "f32" => Type::F32,
                "bool" => Type::Bool,
                "String" => Type::String,
                "char" => Type::Char,
                other => match self.resolve_struct(other) {
                    Some(ty) => ty,
                    None => {
                        self.error(
                            SemanticErrorKind::UnknownType {
                                name: other.to_string(),
                            },
                            named.span,
                        );
                        Type::Error
                    }
                },
            },
            TypeExpression::Tuple(tuple) => Type::Tuple(
                tuple
                    .elements
                    .iter()
                    .map(|element| self.resolve_type(element))
                    .collect(),
            ),
            TypeExpression::Function(function) => {
                let parameters = function
                    .parameters
                    .iter()
                    .map(|parameter| self.resolve_type(parameter))
                    .collect();
                let result = match function.result.as_ref() {
                    TypeExpression::Named(named) if named.name == "nothing" => Type::Unit,
                    other => self.resolve_type(other),
                };

                Type::Function(parameters, Box::new(result))
            }
            TypeExpression::Generic(generic) if generic.name == "Array" => {
                self.resolve_array_type(generic)
            }
            TypeExpression::Generic(generic) if generic.name == "Option" => {
                self.resolve_wrapper_type(generic)
            }
            TypeExpression::Generic(generic) if generic.name == "Result" => {
                self.resolve_wrapper_type(generic)
            }
            TypeExpression::Generic(generic) if generic.name == "List" => {
                self.resolve_list_type(generic)
            }
            TypeExpression::Generic(generic) if generic.name == "Tensor" => {
                self.resolve_tensor_type(generic)
            }
            TypeExpression::Generic(generic) => {
                self.error(
                    SemanticErrorKind::UnsupportedType {
                        name: generic.name.clone(),
                    },
                    generic.span,
                );
                Type::Error
            }
        }
    }

    // `Array[T, N]`
    fn resolve_array_type(&mut self, generic: &GenericType) -> Type {
        let [TypeArgument::Type(element), TypeArgument::Integer(length)] = &generic.arguments[..]
        else {
            self.error(
                SemanticErrorKind::InvalidTypeArguments {
                    name: generic.name.clone(),
                    expected: "an element type and a length, as in `Array[i32, 3]`",
                },
                generic.span,
            );

            return Type::Error;
        };

        let element = self.resolve_type(element);

        if *length == 0 || *length > i32::MAX as usize {
            self.error(SemanticErrorKind::InvalidArrayLength, generic.span);

            return Type::Error;
        }

        Type::Array(Box::new(element), *length)
    }

    // `Option[T]` and `Result[T]`
    fn resolve_wrapper_type(&mut self, generic: &GenericType) -> Type {
        let [TypeArgument::Type(inner)] = &generic.arguments[..] else {
            self.error(
                SemanticErrorKind::InvalidTypeArguments {
                    name: generic.name.clone(),
                    expected: if generic.name == "Option" {
                        "one type, as in `Option[i32]`"
                    } else {
                        "one type, as in `Result[i32]` (a failure always carries a String message)"
                    },
                },
                generic.span,
            );

            return Type::Error;
        };

        let inner = Box::new(self.resolve_type(inner));

        if generic.name == "Option" {
            Type::Option(inner)
        } else {
            Type::Result(inner)
        }
    }

    // `match`: the patterns must fit the type, cover every possibility, and not repeat.
    fn check_match(&mut self, node: &MatchStatement) {
        let scrutinee = self.value_type(&node.scrutinee);

        let ty = match scrutinee {
            Type::Option(_) | Type::Result(_) | Type::Tuple(_) | Type::Struct(_) | Type::Error => {
                scrutinee
            }
            other => {
                self.error(
                    SemanticErrorKind::NotMatchable { found: other },
                    node.scrutinee.span(),
                );

                Type::Error
            }
        };
        let known = !has_error(&ty);

        let mut rows: Vec<Vec<Pat>> = Vec::new(); // The cases that fit, as plain patterns, for the coverage checks below.

        for case in &node.cases {
            let (bindings, fits) = self.pattern_bindings(&case.pattern, &ty);

            if fits && known {
                let pat = normalize(&case.pattern, &ty);

                if !useful(&rows, std::slice::from_ref(&ty), std::slice::from_ref(&pat)) {
                    self.error(SemanticErrorKind::UnreachableCase, case.pattern.span);
                }

                rows.push(vec![pat]);
            }

            self.in_scope(false, |this| {
                for (name, binding) in bindings {
                    this.declare(&name, Entry::Value(binding));
                }

                this.check_statements(&case.body.statements);
            });
        }

        if known {
            let mut missing: Vec<&'static str> = Vec::new();

            for ctor in all_ctors(&ty) {
                let arity = ctor_fields(&ctor, &ty).len();
                let query = Pat::Ctor(ctor.clone(), vec![Pat::Wild; arity]);

                if useful(&rows, std::slice::from_ref(&ty), &[query]) {
                    missing.push(match (&ctor, &ty) {
                        (Ctor::Some, _) => "some(value)",
                        (Ctor::None, _) => "none",
                        (Ctor::Ok, _) => "ok(value)",
                        (Ctor::Fail, _) => "fail(message)",
                        _ => "_",
                    });
                }
            }

            if !missing.is_empty() {
                self.error(
                    SemanticErrorKind::NonExhaustiveMatch { missing },
                    node.scrutinee.span(),
                );
            }
        }
    }

    // Checks `pattern` against the type of the value and gives the names it binds with their types, and whether the pattern fits at all. 
    // Every name is returned even after a mistake, so the body of the case does not report them as unknown.
    fn pattern_bindings(&mut self, pattern: &Pattern, ty: &Type) -> (Vec<(String, Type)>, bool) {
        let mut bindings = Vec::new();
        let fits = self.check_pattern(pattern, ty, &mut bindings);

        for name in pattern.bindings() {
            if !bindings.iter().any(|(known, _)| *known == name.name) {
                bindings.push((name.name.clone(), Type::Error));
            }
        }

        (bindings, fits)
    }

    fn check_pattern(
        &mut self,
        pattern: &Pattern,
        ty: &Type,
        bindings: &mut Vec<(String, Type)>,
    ) -> bool {
        let mismatch = |this: &mut Self, text: &'static str| {
            if !ty.is_error() {
                this.error(
                    SemanticErrorKind::PatternTypeMismatch {
                        pattern: text,
                        found: ty.clone(),
                    },
                    pattern.span,
                );
            }

            false
        };

        match &pattern.kind {
            PatternKind::Wildcard => true,
            PatternKind::Binding(name) => {
                if !bindings.iter().any(|(known, _)| *known == name.name) {
                    bindings.push((name.name.clone(), ty.clone()));
                }

                true
            }
            PatternKind::None => match ty {
                Type::Option(_) | Type::Error => true,
                _ => mismatch(self, "none"),
            },
            PatternKind::Some(inner) => match ty {
                Type::Option(value) => self.check_pattern(inner, value, bindings),
                Type::Error => self.check_pattern(inner, &Type::Error, bindings),
                _ => mismatch(self, "some(...)"),
            },
            PatternKind::Ok(inner) => match ty {
                Type::Result(value) => self.check_pattern(inner, value, bindings),
                Type::Error => self.check_pattern(inner, &Type::Error, bindings),
                _ => mismatch(self, "ok(...)"),
            },
            PatternKind::Fail(inner) => match ty {
                Type::Result(_) => self.check_pattern(inner, &Type::String, bindings),
                Type::Error => self.check_pattern(inner, &Type::Error, bindings),
                _ => mismatch(self, "fail(...)"),
            },
            PatternKind::Tuple(items) => match ty {
                Type::Tuple(types) if types.len() == items.len() => {
                    let mut fits = true;

                    for (item, item_type) in items.iter().zip(types) {
                        fits &= self.check_pattern(item, item_type, bindings);
                    }

                    fits
                }
                Type::Tuple(types) => {
                    self.error(
                        SemanticErrorKind::PatternArityMismatch {
                            expected: types.len(),
                            found: items.len(),
                        },
                        pattern.span,
                    );

                    false
                }
                Type::Error => {
                    for item in items {
                        self.check_pattern(item, &Type::Error, bindings);
                    }

                    true
                }
                _ => mismatch(self, "(...)"),
            },
            PatternKind::Struct { name, fields } => match ty {
                Type::Struct(info) if info.name == name.name => {
                    let mut fits = true;
                    let mut given: Vec<&str> = Vec::new();

                    for field in fields {
                        if given.contains(&field.name.name.as_str()) {
                            self.error(
                                SemanticErrorKind::DuplicateFieldValue {
                                    field: field.name.name.clone(),
                                },
                                field.name.span,
                            );
                            fits = false;

                            continue;
                        }

                        given.push(&field.name.name);

                        match info
                            .fields
                            .iter()
                            .find(|(known, _)| *known == field.name.name)
                        {
                            Some((_, field_type)) => {
                                fits &= self.check_pattern(&field.pattern, field_type, bindings);
                            }
                            None => {
                                self.error(
                                    SemanticErrorKind::UnknownField {
                                        type_name: info.name.clone(),
                                        field: field.name.name.clone(),
                                    },
                                    field.name.span,
                                );
                                fits = false;
                            }
                        }
                    }

                    fits
                }
                Type::Error => {
                    for field in fields {
                        self.check_pattern(&field.pattern, &Type::Error, bindings);
                    }

                    true
                }
                other => {
                    self.error(
                        SemanticErrorKind::StructPatternMismatch {
                            name: name.name.clone(),
                            found: other.clone(),
                        },
                        pattern.span,
                    );

                    false
                }
            },
        }
    }

    // A pattern that must always match (`let (a, b) be ...`, `repeat for each (i, x) in ...`).
    // Gives the names it binds with their types.
    fn check_irrefutable(&mut self, pattern: &Pattern, ty: &Type) -> Vec<(String, Type)> {
        let (bindings, fits) = self.pattern_bindings(pattern, ty);

        if fits && !has_error(ty) {
            let pat = normalize(pattern, ty);

            if useful(&[vec![pat]], std::slice::from_ref(ty), &[Pat::Wild]) {
                self.error(SemanticErrorKind::RefutablePattern, pattern.span);
            }
        }

        bindings
    }

    // `List[T]`
    fn resolve_list_type(&mut self, generic: &GenericType) -> Type {
        let [TypeArgument::Type(element)] = &generic.arguments[..] else {
            self.error(
                SemanticErrorKind::InvalidTypeArguments {
                    name: generic.name.clone(),
                    expected: "one element type, as in `List[i32]`",
                },
                generic.span,
            );

            return Type::Error;
        };

        Type::List(Box::new(self.resolve_type(element)))
    }

    // `Tensor[f32, d1, d2, ...]`: f32 elements and at least one dimension.
    fn resolve_tensor_type(&mut self, generic: &GenericType) -> Type {
        let invalid = |this: &mut Self| {
            this.error(
                SemanticErrorKind::InvalidTypeArguments {
                    name: generic.name.clone(),
                    expected: "`f32` and at least one dimension, as in `Tensor[f32, 2, 3]`",
                },
                generic.span,
            );

            Type::Error
        };

        let Some((TypeArgument::Type(element), dimensions)) = generic.arguments.split_first()
        else {
            return invalid(self);
        };

        let mut shape = Vec::new();

        for dimension in dimensions {
            let TypeArgument::Integer(value) = dimension else {
                return invalid(self);
            };

            shape.push(*value);
        }

        if shape.is_empty() {
            return invalid(self);
        }

        let element = self.resolve_type(element);

        if !element.is_error() && element != Type::F32 {
            return invalid(self);
        }

        if shape.iter().any(|d| *d == 0 || *d > i32::MAX as usize) {
            self.error(SemanticErrorKind::InvalidTensorDimension, generic.span);

            return Type::Error;
        }

        Type::Tensor(shape)
    }

    // ---- statements ----

    fn check_statements(&mut self, statements: &[Statement]) {
        // Signatures are read first so functions can be used before their definition.
        for statement in statements {
            if let Statement::FunctionDefinition(function) = statement {
                let params = function
                    .parameters
                    .iter()
                    .map(|parameter| self.resolve_type(&parameter.type_annotation))
                    .collect();
                let ret = match &function.return_type {
                    Some(type_expression) => self.resolve_type(type_expression),
                    None => Type::Unit,
                };

                self.declare(&function.name.name, Entry::Function { params, ret });
            }
        }

        for statement in statements {
            self.check_statement(statement);
        }
    }

    fn check_statement(&mut self, statement: &Statement) {
        match statement {
            Statement::VariableDeclaration(node) => {
                let declared = match &node.type_annotation {
                    Some(type_expression) => {
                        let expected = self.resolve_type(type_expression);
                        let found = self.check_against(&node.value, &expected);

                        self.expect(&expected, &found, node.value.span());

                        expected
                    }
                    None => self.value_type(&node.value),
                };

                self.declare(&node.name.name, Entry::Value(declared));
            }
            Statement::ConstantDeclaration(node) => {
                let value = self.value_type(&node.value);

                self.declare(&node.name.name, Entry::Value(value));
            }
            Statement::Assignment(node) => self.check_assignment(node),
            Statement::FunctionDefinition(node) => self.check_function(node),
            Statement::StructDefinition(_) => {} // Resolved up front, before any statement is checked.
            Statement::Conditional(node) => {
                for branch in &node.branches {
                    self.check_condition(&branch.condition);
                    self.in_scope(false, |this| this.check_statements(&branch.body.statements));
                }

                if let Some(body) = &node.else_body {
                    self.in_scope(false, |this| this.check_statements(&body.statements));
                }
            }
            Statement::Match(node) => self.check_match(node),
            Statement::Destructuring(node) => {
                let ty = self.value_type(&node.value);
                let bindings = self.check_irrefutable(&node.pattern, &ty);

                for (name, binding) in bindings {
                    self.declare(&name, Entry::Value(binding));
                }
            }
            Statement::ForLoop(node) => {
                let iterable = self.value_type(&node.iterable);

                let variable = match iterable {
                    Type::Range => Type::I32,
                    Type::Array(element, _) | Type::List(element) => *element,
                    Type::Tensor(shape) => tensor_row(&shape),
                    Type::Error => Type::Error,
                    other => {
                        self.error(
                            SemanticErrorKind::NotIterable { found: other },
                            node.iterable.span(),
                        );
                        Type::Error
                    }
                };

                let bindings = match &node.target {
                    LoopTarget::Variable(name) => vec![(name.name.clone(), variable)],
                    LoopTarget::Pattern(pattern) => self.check_irrefutable(pattern, &variable),
                };

                self.in_scope(false, |this| {
                    for (name, binding) in bindings {
                        this.declare(&name, Entry::Value(binding));
                    }

                    this.check_statements(&node.body.statements);
                });
            }
            Statement::WhileLoop(node) => {
                self.check_condition(&node.condition);
                self.in_scope(false, |this| this.check_statements(&node.body.statements));
            }
            Statement::Return(node) => self.check_return(node),
            // Where they may appear is checked during name resolution.
            Statement::Break(_) | Statement::Continue(_) => {}
            Statement::Show(node) => {
                self.value_type(&node.value);
            }
            Statement::Import(node) => {
                // Only the first segment names a module in scope.
                if self.scopes.get_in_current(&node.path[0].name).is_none() {
                    self.declare(&node.path[0].name, Entry::Module);
                }
            }
            Statement::Expression(node) => {
                // The only place where a call that returns nothing is allowed.
                self.check_expression(&node.expression);
            }
        }
    }

    // `set x to v` and `set xs[i][j] to v`
    fn check_assignment(&mut self, node: &Assignment) {
        let slot = match self.scopes.lookup(&node.target.name) {
            Some(lookup) => match lookup.symbol {
                Entry::Value(slot) => Some(slot),
                _ => None,
            },
            None => None,
        };

        let Some(mut slot) = slot else {
            self.value_type(&node.value);

            return;
        };

        for step in &node.path {
            slot = match step {
                Accessor::Index(index) => self.index_step(slot, index, node.target.span),
                Accessor::Field(field) => self.field_type(slot, field),
            };
        }

        let value = self.check_against(&node.value, &slot);

        self.expect(&slot, &value, node.value.span());
    }

    fn check_function(&mut self, function: &FunctionDefinition) {
        // The signature was stored when the scope was entered.
        let Some(Entry::Function { params, ret }) = self.scopes.get_in_current(&function.name.name)
        else {
            return;
        };

        let outer_return = self.return_type.replace(ret);

        self.in_scope(true, |this| {
            for (parameter, ty) in function.parameters.iter().zip(params) {
                this.declare(&parameter.name.name, Entry::Value(ty));
            }

            this.check_statements(&function.body.statements);
        });

        self.return_type = outer_return;
    }

    fn check_return(&mut self, node: &ReturnStatement) {
        let Some(expected) = self.return_type.clone() else {
            return; // `return` outside a function is a name-resolution error.
        };

        match (&node.value, expected) {
            (None, Type::Unit | Type::Error) => {}
            (None, expected) => {
                self.error(
                    SemanticErrorKind::MissingReturnValue { expected },
                    node.span,
                );
            }
            (Some(value), Type::Unit) => {
                self.value_type(value);
                self.error(SemanticErrorKind::ReturnValueInVoidFunction, value.span());
            }
            (Some(value), expected) => {
                let found = self.check_against(value, &expected);

                if !expected.matches(&found) {
                    self.error(
                        SemanticErrorKind::ReturnTypeMismatch { expected, found },
                        value.span(),
                    );
                }
            }
        }
    }

    fn check_condition(&mut self, condition: &Expression) {
        let found = self.value_type(condition);

        if !Type::Bool.matches(&found) {
            self.error(
                SemanticErrorKind::ConditionNotBool { found },
                condition.span(),
            );
        }
    }

    // ---- expressions ----

    // Like `check_expression`, but a call that returns nothing is an error here.
    fn value_type(&mut self, expression: &Expression) -> Type {
        let found = self.check_expression(expression);

        if found == Type::Unit {
            self.error(SemanticErrorKind::VoidValue, expression.span());
            Type::Error
        } else {
            found
        }
    }

    // Checks an expression that must have the type `expected`. 
    // The only difference from `value_type` is that a nested literal such as `[[1.0, 2.0], [3.0, 4.0]]` can become a tensor when a tensor is expected.
    fn check_against(&mut self, expression: &Expression, expected: &Type) -> Type {
        // `none()`, `fail(...)`, `some(...)` and `ok(...)` take their type from here.
        if let Some(found) = self.check_constructor(expression, expected) {
            return found;
        }

        // A lambda takes the types of its parameters from the function type expected here.
        if let Expression::Lambda(node) = expression {
            if let Type::Function(parameters, result) = expected {
                return self.check_lambda(node, Some((parameters, result)));
            }

            if expected.is_error() {
                return self.check_lambda(node, None);
            }
        }

        // A tuple literal: each element takes its type from the tuple expected here.
        if let (Type::Tuple(types), Expression::Tuple(node)) = (expected, expression) {
            if types.len() == node.elements.len() {
                let found: Vec<Type> = node
                    .elements
                    .iter()
                    .zip(types)
                    .map(|(element, wanted)| {
                        let found = self.check_against(element, wanted);

                        self.expect(wanted, &found, element.span());

                        wanted.clone()
                    })
                    .collect();

                return Type::Tuple(found);
            }
        }

        // After a bad type, `[]` is not reported again.
        if let (Type::Error, Expression::Array(node)) = (expected, expression) {
            if node.elements.is_empty() {
                return Type::Error;
            }
        }

        // A literal such as `[]` or `[1, 2]` becomes a list when a list is expected.
        if let (Type::List(element), Expression::Array(node)) = (expected, expression) {
            for item in &node.elements {
                let found = self.check_against(item, element);

                self.expect(element, &found, item.span());
            }

            return expected.clone();
        }

        // An array of lists (or options, ...): each element takes its type from the array.
        if let (Type::Array(element, size), Expression::Array(node)) = (expected, expression) {
            if holds_container(element) && node.elements.len() == *size {
                for item in &node.elements {
                    let found = self.check_against(item, element);

                    self.expect(element, &found, item.span());
                }

                return expected.clone();
            }
        }

        if let (Type::Tensor(shape), Expression::Array(node)) = (expected, expression) {
            self.check_tensor_elements(node, shape);

            return expected.clone();
        }

        self.value_type(expression)
    }

    // Checks that a literal fits one level of a tensor shape, then goes deeper.
    fn check_tensor_elements(&mut self, node: &ArrayExpression, shape: &[usize]) {
        if node.elements.len() != shape[0] {
            self.error(
                SemanticErrorKind::TensorLiteralLength {
                    expected: shape[0],
                    found: node.elements.len(),
                },
                node.span,
            );
        }

        for element in &node.elements {
            if shape.len() == 1 {
                let found = self.value_type(element);

                self.expect(&Type::F32, &found, element.span());
            } else if let Expression::Array(inner) = element {
                self.check_tensor_elements(inner, &shape[1..]);
            } else {
                // Not a literal, but a value that may already be a tensor row.
                let found = self.value_type(element);

                self.expect(&Type::Tensor(shape[1..].to_vec()), &found, element.span());
            }
        }
    }

    fn check_expression(&mut self, expression: &Expression) -> Type {
        match expression {
            Expression::Literal(node) => self.check_literal(node),
            Expression::Identifier(node) => match self.scopes.lookup(&node.name) {
                Some(lookup) => match lookup.symbol {
                    Entry::Value(ty) => ty,
                    Entry::Function { params, ret } => Type::Function(params, Box::new(ret)),
                    Entry::Builtin(_) | Entry::Module => {
                        self.error(
                            SemanticErrorKind::NotAValue {
                                name: node.name.clone(),
                            },
                            node.span,
                        );
                        Type::Error
                    }
                },
                None => Type::Error,
            },
            Expression::Unary(node) => self.check_unary(node),
            Expression::Binary(node) => self.check_binary(node),
            Expression::Call(node) => self.check_call(node),
            Expression::Index(node) => {
                let target = self.value_type(&node.target);

                self.index_step(target, &node.index, node.target.span())
            }
            Expression::Grouping(node) => self.value_type(&node.expression),
            Expression::Range(node) => {
                for bound in [&node.start, &node.end] {
                    let found = self.value_type(bound);

                    if !Type::I32.matches(&found) {
                        self.error(
                            SemanticErrorKind::RangeBoundNotInteger { found },
                            bound.span(),
                        );
                    }
                }

                Type::Range
            }
            Expression::Array(node) => self.check_array(node),
            Expression::Lambda(node) => self.check_lambda(node, None),
            Expression::Tuple(node) => Type::Tuple(
                node.elements
                    .iter()
                    .map(|element| self.value_type(element))
                    .collect(),
            ),
            Expression::Field(node) => {
                let target = self.value_type(&node.target);

                self.field_type(target, &node.field)
            }
            Expression::Struct(node) => self.check_struct_literal(node),
            Expression::Interpolated(node) => {
                for part in &node.parts {
                    if let StringPart::Expression(expression) = part {
                        let found = self.value_type(expression);

                        self.check_has_text_form(&found, Some(expression.span()));
                    }
                }

                Type::String
            }
        }
    }

    // Every value can be shown as text except a range, which has no value of its own.
    fn check_has_text_form(&mut self, found: &Type, span: Option<Span>) {
        if let (Type::Range, Some(span)) = (found, span) {
            self.error(
                SemanticErrorKind::NotConvertibleToText {
                    found: found.clone(),
                },
                span,
            );
        }
    }

    // `[a, b, c]`: every element must have the type of the first one.
    fn check_array(&mut self, node: &ArrayExpression) -> Type {
        if node.elements.is_empty() {
            self.error(SemanticErrorKind::EmptyArrayLiteral, node.span);

            return Type::Error;
        }

        let types: Vec<Type> = node
            .elements
            .iter()
            .map(|element| self.value_type(element))
            .collect();

        // The first element whose type is known sets the type of the array.
        let element = types
            .iter()
            .find(|ty| !ty.is_error())
            .cloned()
            .unwrap_or(Type::Error);

        if element == Type::Range {
            self.error(
                SemanticErrorKind::InvalidElementType { found: element },
                node.span,
            );

            return Type::Error;
        }

        for (expression, found) in node.elements.iter().zip(&types) {
            self.expect(&element, found, expression.span());
        }

        Type::Array(Box::new(element), node.elements.len())
    }

    // Checks `container[index]` and returns the type of the element.
    // `container_span` is where a "cannot index" error points.
    fn index_step(&mut self, container: Type, index: &Expression, container_span: Span) -> Type {
        let found = self.value_type(index);

        if !Type::I32.matches(&found) {
            self.error(SemanticErrorKind::IndexNotInteger { found }, index.span());
        }

        match container {
            Type::Array(element, length) => {
                if let Some(value) = constant_index(index) {
                    if value < 0 || value >= length as i64 {
                        self.error(
                            SemanticErrorKind::ConstantIndexOutOfBounds {
                                index: value,
                                length,
                            },
                            index.span(),
                        );
                    }
                }

                *element
            }
            Type::List(element) => *element,
            Type::Tensor(shape) => {
                if let Some(value) = constant_index(index) {
                    if value < 0 || value >= shape[0] as i64 {
                        self.error(
                            SemanticErrorKind::ConstantIndexOutOfBounds {
                                index: value,
                                length: shape[0],
                            },
                            index.span(),
                        );
                    }
                }

                tensor_row(&shape)
            }
            Type::Error => Type::Error,
            other => {
                self.error(
                    SemanticErrorKind::NotIndexable { found: other },
                    container_span,
                );
                Type::Error
            }
        }
    }

    fn check_literal(&mut self, node: &LiteralExpression) -> Type {
        match &node.value {
            Literal::Integer(value) => {
                if *value > i64::from(i32::MAX) {
                    self.error(SemanticErrorKind::IntegerLiteralOutOfRange, node.span);
                }

                Type::I32
            }
            Literal::Float(value) => {
                if (*value as f32).is_infinite() {
                    self.error(SemanticErrorKind::FloatLiteralOutOfRange, node.span);
                }

                Type::F32
            }
            Literal::Boolean(_) => Type::Bool,
            Literal::String(_) => Type::String,
            Literal::Char(_) => Type::Char,
        }
    }

    fn check_unary(&mut self, node: &UnaryExpression) -> Type {
        // `-2147483648` is a valid i32 even though `2147483648` alone is not.
        if node.operator == UnaryOperator::Negate {
            if let Expression::Literal(LiteralExpression {
                value: Literal::Integer(value),
                ..
            }) = node.operand.as_ref()
            {
                if *value == i64::from(i32::MAX) + 1 {
                    return Type::I32;
                }
            }
        }

        let operand = self.value_type(&node.operand);
        let is_not = node.operator == UnaryOperator::Not;

        let (operator, allowed) = match node.operator {
            UnaryOperator::Negate => (
                "-",
                operand.is_numeric() || matches!(operand, Type::Tensor(_)),
            ),
            UnaryOperator::Not => ("not", operand == Type::Bool),
        };

        if operand.is_error() {
            return if is_not { Type::Bool } else { Type::Error };
        }

        if !allowed {
            self.error(
                SemanticErrorKind::InvalidOperandType {
                    operator,
                    found: operand,
                },
                node.span,
            );

            return if is_not { Type::Bool } else { Type::Error };
        }

        operand
    }

    fn check_binary(&mut self, node: &BinaryExpression) -> Type {
        use BinaryOperator::*;

        // `xs is equal to [1, 2]` or `o is equal to none()`: the other side gives the type.
        let comparing = matches!(node.operator, Equal | NotEqual);
        let (left, right) = if comparing && self.needs_context(&node.right) {
            let left = self.value_type(&node.left);
            let right = self.check_against(&node.right, &left);

            (left, right)
        } else if comparing && self.needs_context(&node.left) {
            let right = self.value_type(&node.right);
            let left = self.check_against(&node.left, &right);

            (left, right)
        } else {
            let left = self.value_type(&node.left);
            let right = self.value_type(&node.right);

            (left, right)
        };
        let operator = operator_text(node.operator);
        let has_error = left.is_error() || right.is_error();

        // Comparisons and logical operators always produce bool, so later checks (such as a `when` condition) still work after an operand error.
        match node.operator {
            And | Or => {
                if !has_error && !(left == Type::Bool && right == Type::Bool) {
                    self.operand_error(operator, left, right, node.span);
                }

                Type::Bool
            }
            Add | Subtract | Multiply | Divide | Modulo => {
                if has_error {
                    return Type::Error;
                }

                if left == right && left.is_numeric() {
                    return left;
                }

                // `"a" + "b"` joins two strings; nothing else is mixed in.
                if node.operator == Add && left == Type::String && right == Type::String {
                    return Type::String;
                }

                // Tensors: elementwise with a tensor of the same shape, or with an f32.
                if node.operator != Modulo {
                    match (&left, &right) {
                        (Type::Tensor(a), Type::Tensor(b)) if a != b => {
                            self.error(
                                SemanticErrorKind::TensorShapeMismatch {
                                    operator,
                                    left,
                                    right,
                                },
                                node.span,
                            );

                            return Type::Error;
                        }
                        (Type::Tensor(_), Type::Tensor(_)) => return left,
                        (Type::Tensor(_), Type::F32) => return left,
                        (Type::F32, Type::Tensor(_)) => return right,
                        _ => {}
                    }
                }

                self.operand_error(operator, left, right, node.span);
                Type::Error
            }
            MatrixMultiply => {
                if has_error {
                    return Type::Error;
                }

                match (&left, &right) {
                    (Type::Tensor(a), Type::Tensor(b))
                        if a.len() == 2 && b.len() == 2 && a[1] == b[0] =>
                    {
                        Type::Tensor(vec![a[0], b[1]])
                    }
                    (Type::Tensor(_), Type::Tensor(_)) => {
                        self.error(
                            SemanticErrorKind::MatrixMultiplyShape { left, right },
                            node.span,
                        );
                        Type::Error
                    }
                    _ => {
                        self.operand_error(operator, left, right, node.span);
                        Type::Error
                    }
                }
            }
            Equal | NotEqual => {
                if !has_error && !(left.matches(&right) && left.is_comparable()) {
                    self.operand_error(operator, left, right, node.span);
                }

                Type::Bool
            }
            Greater | Less | GreaterEqual | LessEqual => {
                let ordered = left.is_numeric() || left == Type::Char;

                if !has_error && !(left == right && ordered) {
                    self.operand_error(operator, left, right, node.span);
                }

                Type::Bool
            }
        }
    }

    fn operand_error(&mut self, operator: &'static str, left: Type, right: Type, span: Span) {
        let kind = if left == right {
            SemanticErrorKind::InvalidOperandType {
                operator,
                found: left,
            }
        } else {
            SemanticErrorKind::MismatchedOperands {
                operator,
                left,
                right,
            }
        };

        self.error(kind, span);
    }

    fn check_call(&mut self, call: &FunctionCall) -> Type {
        let callee = match call.callee.as_ref() {
            Expression::Identifier(callee) => match self.scopes.lookup(&callee.name) {
                Some(lookup) => match lookup.symbol {
                    Entry::Function { params, ret } => Some((callee.name.clone(), params, ret)),
                    Entry::Builtin(builtin) => {
                        return self.check_builtin_call(builtin, call);
                    }
                    Entry::Value(Type::Function(params, ret)) => {
                        Some((callee.name.clone(), params, *ret))
                    }
                    Entry::Value(found) => {
                        if !found.is_error() {
                            self.error(
                                SemanticErrorKind::ExpressionNotCallable { found },
                                callee.span,
                            );
                        }
                        None
                    }
                    Entry::Module => {
                        self.error(
                            SemanticErrorKind::NotCallable {
                                name: callee.name.clone(),
                            },
                            callee.span,
                        );
                        None
                    }
                },
                None => None,
            },
            other => match self.value_type(other) {
                Type::Function(params, ret) => Some(("a function value".to_string(), params, *ret)),
                found => {
                    if !found.is_error() {
                        self.error(
                            SemanticErrorKind::ExpressionNotCallable { found },
                            other.span(),
                        );
                    }

                    None
                }
            },
        };

        let params_known = callee.as_ref().map(|(_, params, _)| params.clone());
        let arguments: Vec<Type> = call
            .arguments
            .iter()
            .enumerate()
            .map(
                |(index, argument)| match params_known.as_ref().and_then(|p| p.get(index)) {
                    Some(expected) => self.check_against(argument, expected),
                    None => self.value_type(argument),
                },
            )
            .collect();

        let Some((name, params, ret)) = callee else {
            return Type::Error;
        };

        // The resolver counts the arguments of a declared function; a function value is only known here.
        if params.len() != call.arguments.len()
            && !matches!(call.callee.as_ref(), Expression::Identifier(c) if self.is_declared_function(&c.name))
        {
            self.error(
                SemanticErrorKind::WrongArgumentCount {
                    name: name.clone(),
                    expected: params.len(),
                    found: call.arguments.len(),
                },
                call.span,
            );
        }

        // A wrong number of arguments is a name-resolution error; compare the ones present.
        for (index, ((expected, found), argument)) in params
            .iter()
            .zip(&arguments)
            .zip(&call.arguments)
            .enumerate()
        {
            if !expected.matches(found) {
                self.error(
                    SemanticErrorKind::ArgumentTypeMismatch {
                        function: name.clone(),
                        position: index + 1,
                        expected: expected.clone(),
                        found: found.clone(),
                    },
                    argument.span(),
                );
            }
        }

        ret
    }

    fn is_declared_function(&self, name: &str) -> bool {
        matches!(
            self.scopes.lookup(name).map(|lookup| lookup.symbol),
            Some(Entry::Function { .. })
        )
    }

    fn check_builtin_call(&mut self, builtin: Builtin, call: &FunctionCall) -> Type {
        match builtin {
            Builtin::Length => self.check_length_call(call),
            Builtin::Text => {
                let found = self.single_argument(call);

                self.check_has_text_form(&found, call.arguments.first().map(|a| a.span()));

                Type::String
            }
            Builtin::Zeros => self.check_tensor_constructor("zeros", call),
            Builtin::Ones => self.check_tensor_constructor("ones", call),
            Builtin::Transpose => {
                let found = self.single_argument(call);

                match found {
                    Type::Tensor(shape) if shape.len() == 2 => {
                        Type::Tensor(vec![shape[1], shape[0]])
                    }
                    Type::Error => Type::Error,
                    other => {
                        self.error(
                            SemanticErrorKind::ExpectedTensor {
                                found: other,
                                needs: "a 2-dimensional tensor",
                            },
                            call.arguments[0].span(),
                        );
                        Type::Error
                    }
                }
            }
            Builtin::Sum => match self.single_argument(call) {
                Type::Tensor(_) => Type::F32,
                Type::List(element) | Type::Array(element, _)
                    if matches!(*element, Type::I32 | Type::F32 | Type::Error) =>
                {
                    match *element {
                        Type::I32 => Type::I32,
                        _ => Type::F32,
                    }
                }
                Type::Error => Type::F32,
                other => {
                    self.error(
                        SemanticErrorKind::ExpectedTensor {
                            found: other,
                            needs: "a tensor, or a list of i32 or f32",
                        },
                        call.arguments[0].span(),
                    );
                    Type::F32
                }
            },
            Builtin::Value(function) => self.check_value_function(function, call),
            Builtin::Append => self.check_append_call(call),
            Builtin::Split => self.check_signature(
                "split",
                call,
                &[Type::String, Type::String],
                Type::List(Box::new(Type::String)),
            ),
            Builtin::Join => self.check_signature(
                "join",
                call,
                &[Type::List(Box::new(Type::String)), Type::String],
                Type::String,
            ),
            Builtin::Lines => self.check_signature(
                "lines",
                call,
                &[Type::String],
                Type::List(Box::new(Type::String)),
            ),
            Builtin::ReadLines => self.check_signature(
                "read_lines",
                call,
                &[Type::String],
                Type::List(Box::new(Type::String)),
            ),
            Builtin::WriteLines => self.check_signature(
                "write_lines",
                call,
                &[Type::String, Type::List(Box::new(Type::String))],
                Type::Unit,
            ),
            Builtin::Ask => self.check_string_arguments("ask", call, Type::String),
            Builtin::ToI32 => self.check_string_arguments("to_i32", call, Type::I32),
            Builtin::ToF32 => self.check_string_arguments("to_f32", call, Type::F32),
            Builtin::ReadFile => self.check_string_arguments("read_file", call, Type::String),
            Builtin::WriteFile => self.check_string_arguments("write_file", call, Type::Unit),
            Builtin::AppendFile => self.check_string_arguments("append_file", call, Type::Unit),
            Builtin::FileExists => self.check_string_arguments("file_exists", call, Type::Bool),
            Builtin::Relu | Builtin::Exp => match self.single_argument(call) {
                found @ (Type::F32 | Type::Tensor(_) | Type::Error) => found,
                other => {
                    self.error(
                        SemanticErrorKind::ExpectedTensor {
                            found: other,
                            needs: "an f32 or a tensor",
                        },
                        call.arguments[0].span(),
                    );
                    Type::Error
                }
            },
        }
    }

    // The checker's side of `some`, `none`, `ok`, `fail`, `unwrap`, the `try_...` functions and the other built-ins that work with Option, Result and List.
    fn check_value_function(&mut self, function: ValueFunction, call: &FunctionCall) -> Type {
        use ValueFunction::*;

        let string = || Type::String;
        let lines = || Type::List(Box::new(Type::String));
        let option = |inner: Type| Type::Option(Box::new(inner));
        let result = |inner: Type| Type::Result(Box::new(inner));

        match function {
            Present => {
                let found = self.single_argument(call);

                option(found)
            }
            Success => {
                let found = self.single_argument(call);

                result(found)
            }
            // These two have no value to take their type from.
            Absent | Failure => {
                for argument in &call.arguments {
                    let found = self.value_type(argument);

                    if !Type::String.matches(&found) {
                        self.error(
                            SemanticErrorKind::ArgumentTypeMismatch {
                                function: "fail".to_string(),
                                position: 1,
                                expected: Type::String,
                                found,
                            },
                            argument.span(),
                        );
                    }
                }

                self.error(
                    SemanticErrorKind::NeedsKnownType {
                        function: function.name(),
                        example: function.example(),
                    },
                    call.span,
                );

                Type::Error
            }
            IsSome | IsNone => {
                self.check_kind(call, "an Option", |ty| matches!(ty, Type::Option(_)));

                Type::Bool
            }
            IsOk | IsFail => {
                self.check_kind(call, "a Result", |ty| matches!(ty, Type::Result(_)));

                Type::Bool
            }
            ErrorOf => {
                self.check_kind(call, "a Result", |ty| matches!(ty, Type::Result(_)));

                string()
            }
            Unwrap => self.check_unwrap(call, false),
            UnwrapOr => self.check_unwrap(call, true),
            TryToI32 => self.check_signature("try_to_i32", call, &[string()], option(Type::I32)),
            TryToF32 => self.check_signature("try_to_f32", call, &[string()], option(Type::F32)),
            TryAsk => self.check_signature("try_ask", call, &[string()], option(string())),
            TryReadFile => {
                self.check_signature("try_read_file", call, &[string()], result(string()))
            }
            TryReadLines => {
                self.check_signature("try_read_lines", call, &[string()], result(lines()))
            }
            TryWriteFile => self.check_signature(
                "try_write_file",
                call,
                &[string(), string()],
                result(Type::Bool),
            ),
            TryAppendFile => self.check_signature(
                "try_append_file",
                call,
                &[string(), string()],
                result(Type::Bool),
            ),
            TryWriteLines => self.check_signature(
                "try_write_lines",
                call,
                &[string(), lines()],
                result(Type::Bool),
            ),
            RemoveAt | TryRemoveAt | InsertAt | Contains | IndexOf | Slice => {
                self.check_list_operation(function, call)
            }
            SortBy | SortedBy | SortWith | SortedWith => {
                self.check_ordering_function(function, call)
            }
            Min | Max | Count | Unique => self.check_statistics(function, call),
            Map | Filter | Reduce | MinBy | MaxBy | ForEach | Any | All | FlatMap => {
                self.check_higher_order(function, call)
            }
            ZipWith => self.check_zip_with(call),
            Zip | Enumerate | Take | Drop => self.check_pairing(function, call),
            Sort | Reverse | Sorted | Reversed | Extend => {
                self.check_sequence_operation(function, call)
            }
            First | Last | Pop => {
                let found = self.single_argument(call);

                match found {
                    Type::List(element) => option(*element),
                    Type::Error => Type::Error,
                    found => {
                        self.error(
                            SemanticErrorKind::ExpectedKind {
                                needs: "a List",
                                found,
                            },
                            call.span,
                        );

                        Type::Error
                    }
                }
            }
        }
    }

    // `function(a: i32, b) -> expression`. 
    // `expected` gives the types the context asks for; an expected result of `Error` means that any result will do.
    fn check_lambda(
        &mut self,
        node: &LambdaExpression,
        expected: Option<(&[Type], &Type)>,
    ) -> Type {
        let mut parameters = Vec::with_capacity(node.parameters.len());

        for (position, parameter) in node.parameters.iter().enumerate() {
            let given = expected.and_then(|(types, _)| types.get(position));

            let ty = match (&parameter.type_annotation, given) {
                (Some(annotation), _) => self.resolve_type(annotation),
                (None, Some(ty)) => ty.clone(),
                // A wrong number of parameters is reported where the types are compared.
                (None, None) if expected.is_some() => Type::Error,
                (None, None) => {
                    self.error(
                        SemanticErrorKind::LambdaParameterNeedsType {
                            name: parameter.name.name.clone(),
                        },
                        parameter.span,
                    );

                    Type::Error
                }
            };

            parameters.push(ty);
        }

        let wanted = expected
            .map(|(_, result)| result.clone())
            .filter(|result| !result.is_error() && *result != Type::Unit);

        // The result of a block body: the `returns` type, else what the context asks for, else nothing.
        let declared = match &node.return_type {
            Some(annotation) => self.resolve_type(annotation),
            None => wanted.clone().unwrap_or(Type::Unit),
        };

        let mut body = Type::Error;

        self.in_scope(false, |this| {
            // The name of the lambda is visible inside its own body.
            if let Some(name) = &node.name {
                let known = match &node.body {
                    LambdaBody::Block(_) => declared.clone(),
                    LambdaBody::Expression(_) => wanted.clone().unwrap_or(Type::Error),
                };

                this.declare(
                    &name.name,
                    Entry::Function {
                        params: parameters.clone(),
                        ret: known,
                    },
                );
            }

            this.in_scope(false, |this| {
                for (parameter, ty) in node.parameters.iter().zip(&parameters) {
                    this.declare(&parameter.name.name, Entry::Value(ty.clone()));
                }

                match &node.body {
                    LambdaBody::Expression(expression) => {
                        body = match &wanted {
                            Some(result) => this.check_against(expression, result),
                            // A call to a function that returns nothing is a fine body: the
                            // lambda then returns nothing too.
                            None => this.check_expression(expression),
                        };
                    }
                    LambdaBody::Block(block) => {
                        let outer_return = this.return_type.replace(declared.clone());

                        this.check_statements(&block.statements);
                        this.return_type = outer_return;
                        body = declared.clone();
                    }
                }
            });
        });

        Type::Function(parameters, Box::new(body))
    }

    // An integer argument of a built-in (an index or a bound).
    fn check_integer_argument(&mut self, function: &str, call: &FunctionCall, position: usize) {
        let argument = &call.arguments[position - 1];
        let found = self.check_against(argument, &Type::I32);

        if !Type::I32.matches(&found) {
            self.error(
                SemanticErrorKind::ArgumentTypeMismatch {
                    function: function.to_string(),
                    position,
                    expected: Type::I32,
                    found,
                },
                argument.span(),
            );
        }
    }

    // `sort_by`, `sorted_by`, `sort_with` and `sorted_with`.
    fn check_ordering_function(&mut self, function: ValueFunction, call: &FunctionCall) -> Type {
        use ValueFunction::*;

        let copies = matches!(function, SortedBy | SortedWith);
        let name = match function {
            SortBy => "sort_by",
            SortedBy => "sorted_by",
            SortWith => "sort_with",
            _ => "sorted_with",
        };
        let found = self.value_type(&call.arguments[0]);
        let element = match &found {
            Type::List(element) => (**element).clone(),
            Type::Array(element, _) if copies => (**element).clone(),
            other => {
                if !other.is_error() {
                    self.error(
                        SemanticErrorKind::ExpectedKind {
                            needs: if copies {
                                "a List or an Array"
                            } else {
                                "a List"
                            },
                            found: other.clone(),
                        },
                        call.arguments[0].span(),
                    );
                }

                self.value_type(&call.arguments[1]);

                return if copies { Type::Error } else { Type::Unit };
            }
        };
        // A lambda takes its parameter types from the elements.
        let wanted = if matches!(function, SortBy | SortedBy) {
            Type::Function(vec![element.clone()], Box::new(Type::Error))
        } else {
            Type::Function(vec![element.clone(), element.clone()], Box::new(Type::I32))
        };
        let given = self.check_against(&call.arguments[1], &wanted);
        let span = call.arguments[1].span();

        if !given.is_error() {
            if matches!(function, SortBy | SortedBy) {
                let fits = matches!(
                    &given,
                    Type::Function(parameters, result)
                        if parameters.len() == 1
                            && element.matches(&parameters[0])
                            && matches!(**result, Type::I32 | Type::F32 | Type::String | Type::Char | Type::Error)
                );

                if !fits {
                    self.error(
                        SemanticErrorKind::InvalidKeyFunction {
                            function: name,
                            element: element.clone(),
                            found: given,
                        },
                        span,
                    );
                }
            } else {
                let expected =
                    Type::Function(vec![element.clone(), element.clone()], Box::new(Type::I32));

                if !expected.matches(&given) {
                    self.error(
                        SemanticErrorKind::ArgumentTypeMismatch {
                            function: name.to_string(),
                            position: 2,
                            expected,
                            found: given,
                        },
                        span,
                    );
                }
            }
        }

        if copies {
            Type::List(Box::new(element))
        } else {
            Type::Unit
        }
    }

    // `map`, `filter`, `reduce`, `min_by` and `max_by`.
    fn check_higher_order(&mut self, function: ValueFunction, call: &FunctionCall) -> Type {
        use ValueFunction::*;

        let found = self.value_type(&call.arguments[0]);
        let element = match &found {
            Type::List(element) | Type::Array(element, _) => (**element).clone(),
            other => {
                if !other.is_error() {
                    self.error(
                        SemanticErrorKind::ExpectedKind {
                            needs: "a List or an Array",
                            found: other.clone(),
                        },
                        call.arguments[0].span(),
                    );
                }

                for argument in &call.arguments[1..] {
                    self.value_type(argument);
                }

                return match function {
                    MinBy | MaxBy => Type::Option(Box::new(Type::Error)),
                    ForEach => Type::Unit,
                    Any | All => Type::Bool,
                    _ => Type::Error,
                };
            }
        };

        match function {
            Map | MinBy | MaxBy => {
                let wanted = Type::Function(vec![element.clone()], Box::new(Type::Error));
                let argument = &call.arguments[1];
                let given = self.check_against(argument, &wanted);
                let key_name = if function == MinBy {
                    "min_by"
                } else {
                    "max_by"
                };
                let complaint = |found: Type, element: Type| {
                    if function == Map {
                        SemanticErrorKind::InvalidMappingFunction { element, found }
                    } else {
                        SemanticErrorKind::InvalidKeyFunction {
                            function: key_name,
                            element,
                            found,
                        }
                    }
                };

                let Type::Function(parameters, result) = &given else {
                    if !given.is_error() {
                        self.error(complaint(given.clone(), element.clone()), argument.span());
                    }

                    return match function {
                        Map => Type::Error,
                        _ => Type::Option(Box::new(element)),
                    };
                };

                let fits = parameters.len() == 1 && element.matches(&parameters[0]);
                let sortable = function == Map
                    || matches!(
                        **result,
                        Type::I32 | Type::F32 | Type::String | Type::Char | Type::Error
                    );

                if !fits || !sortable {
                    self.error(complaint(given.clone(), element.clone()), argument.span());
                }

                if function == Map {
                    return if fits {
                        Type::List(result.clone())
                    } else {
                        Type::Error
                    };
                }

                Type::Option(Box::new(element))
            }
            Filter | Any | All | ForEach => {
                let (name, result) = match function {
                    Filter => ("filter", Type::Bool),
                    Any => ("any", Type::Bool),
                    All => ("all", Type::Bool),
                    _ => ("for_each", Type::Unit),
                };
                let expected = Type::Function(vec![element.clone()], Box::new(result));
                let argument = &call.arguments[1];
                let given = self.check_against(argument, &expected);

                if !expected.matches(&given) {
                    self.error(
                        SemanticErrorKind::ArgumentTypeMismatch {
                            function: name.to_string(),
                            position: 2,
                            expected,
                            found: given,
                        },
                        argument.span(),
                    );
                }

                match function {
                    Filter => Type::List(Box::new(element)),
                    ForEach => Type::Unit,
                    _ => Type::Bool,
                }
            }
            FlatMap => {
                let wanted = Type::Function(vec![element.clone()], Box::new(Type::Error));
                let argument = &call.arguments[1];
                let given = self.check_against(argument, &wanted);
                let complaint = SemanticErrorKind::InvalidFlatMapFunction {
                    element: element.clone(),
                    found: given.clone(),
                };

                let Type::Function(parameters, result) = &given else {
                    if !given.is_error() {
                        self.error(complaint, argument.span());
                    }

                    return Type::Error;
                };

                if parameters.len() != 1 || !element.matches(&parameters[0]) {
                    self.error(complaint, argument.span());

                    return Type::Error;
                }

                match &**result {
                    Type::List(_) => (**result).clone(),
                    // `[n, n * n]` is an Array until something asks for a List.
                    Type::Array(part, _) => Type::List(part.clone()),
                    Type::Error => Type::List(Box::new(Type::Error)),
                    _ => {
                        self.error(complaint, argument.span());

                        Type::Error
                    }
                }
            }
            _ => {
                // reduce(items, start, combine): `combine` takes the running value and an item.
                let start = self.value_type(&call.arguments[1]);
                let expected =
                    Type::Function(vec![start.clone(), element], Box::new(start.clone()));
                let argument = &call.arguments[2];
                let given = self.check_against(argument, &expected);

                if !expected.matches(&given) {
                    self.error(
                        SemanticErrorKind::ArgumentTypeMismatch {
                            function: "reduce".to_string(),
                            position: 3,
                            expected,
                            found: given,
                        },
                        argument.span(),
                    );
                }

                start
            }
        }
    }

    // The element type of a List or an Array argument; anything else is reported.
    fn sequence_element(&mut self, argument: &Expression) -> Type {
        match self.value_type(argument) {
            Type::List(element) | Type::Array(element, _) => *element,
            other => {
                if !other.is_error() {
                    self.error(
                        SemanticErrorKind::ExpectedKind {
                            needs: "a List or an Array",
                            found: other,
                        },
                        argument.span(),
                    );
                }

                Type::Error
            }
        }
    }

    // `zip(a, b)`, `enumerate(x)`, `take(x, n)` and `drop(x, n)`.
    fn check_pairing(&mut self, function: ValueFunction, call: &FunctionCall) -> Type {
        use ValueFunction::*;

        let first = self.sequence_element(&call.arguments[0]);

        match function {
            Zip => {
                let second = self.sequence_element(&call.arguments[1]);

                Type::List(Box::new(Type::Tuple(vec![first, second])))
            }
            Enumerate => Type::List(Box::new(Type::Tuple(vec![Type::I32, first]))),
            _ => {
                let name = if function == Take { "take" } else { "drop" };

                self.check_integer_argument(name, call, 2);

                Type::List(Box::new(first))
            }
        }
    }

    // `zip_with(a, b, f)`: `f` takes one item of each list.
    fn check_zip_with(&mut self, call: &FunctionCall) -> Type {
        let mut elements = Vec::new();

        for argument in &call.arguments[..2] {
            let found = self.value_type(argument);

            match &found {
                Type::List(element) | Type::Array(element, _) => elements.push((**element).clone()),
                other => {
                    if !other.is_error() {
                        self.error(
                            SemanticErrorKind::ExpectedKind {
                                needs: "a List or an Array",
                                found: other.clone(),
                            },
                            argument.span(),
                        );
                    }

                    elements.push(Type::Error);
                }
            }
        }

        let wanted = Type::Function(elements.clone(), Box::new(Type::Error));
        let argument = &call.arguments[2];
        let given = self.check_against(argument, &wanted);
        let complaint = SemanticErrorKind::InvalidZipFunction {
            first: elements[0].clone(),
            second: elements[1].clone(),
            found: given.clone(),
        };

        let Type::Function(parameters, result) = &given else {
            if !given.is_error() {
                self.error(complaint, argument.span());
            }

            return Type::List(Box::new(Type::Error));
        };

        let fits = parameters.len() == 2
            && elements[0].matches(&parameters[0])
            && elements[1].matches(&parameters[1]);

        if !fits {
            self.error(complaint, argument.span());

            return Type::List(Box::new(Type::Error));
        }

        Type::List(result.clone())
    }

    // `min`, `max`, `count` and `unique`.
    fn check_statistics(&mut self, function: ValueFunction, call: &FunctionCall) -> Type {
        use ValueFunction::*;

        let found = self.value_type(&call.arguments[0]);
        let element = match &found {
            Type::List(element) | Type::Array(element, _) => Some((**element).clone()),
            _ => None,
        };
        let is_text = found == Type::String && function == Count;

        if element.is_none() && !is_text {
            if !found.is_error() {
                self.error(
                    SemanticErrorKind::ExpectedKind {
                        needs: if function == Count {
                            "a List, an Array or a String"
                        } else {
                            "a List or an Array"
                        },
                        found: found.clone(),
                    },
                    call.arguments[0].span(),
                );
            }

            if function == Count {
                self.value_type(&call.arguments[1]);
            }

            return match function {
                Count => Type::I32,
                Unique => Type::Error,
                _ => Type::Option(Box::new(Type::Error)),
            };
        }

        let element = element.unwrap_or(Type::String);

        match function {
            Min | Max => {
                if !matches!(
                    element,
                    Type::I32 | Type::F32 | Type::String | Type::Char | Type::Error
                ) {
                    self.error(
                        SemanticErrorKind::NotSortableElements { found },
                        call.arguments[0].span(),
                    );
                }

                Type::Option(Box::new(element))
            }
            _ => {
                if !is_text && !element.is_comparable() {
                    self.error(
                        SemanticErrorKind::NotComparableElements {
                            found: found.clone(),
                        },
                        call.arguments[0].span(),
                    );
                }

                if function == Unique {
                    return Type::List(Box::new(element));
                }

                let value = &call.arguments[1];
                let given = self.check_against(value, &element);

                if !element.matches(&given) {
                    self.error(
                        SemanticErrorKind::ArgumentTypeMismatch {
                            function: "count".to_string(),
                            position: 2,
                            expected: element,
                            found: given,
                        },
                        value.span(),
                    );
                }

                Type::I32
            }
        }
    }

    // `sort`, `reverse`, `sorted`, `reversed` and `extend`.
    fn check_sequence_operation(&mut self, function: ValueFunction, call: &FunctionCall) -> Type {
        use ValueFunction::*;

        let copies = matches!(function, Sorted | Reversed);
        let found = self.value_type(&call.arguments[0]);
        let element = match &found {
            Type::List(element) => Some((**element).clone()),
            Type::Array(element, _) if copies => Some((**element).clone()),
            _ => None,
        };

        let result = |element: Type| match function {
            Sorted | Reversed => Type::List(Box::new(element)),
            _ => Type::Unit,
        };

        let Some(element) = element else {
            if !found.is_error() {
                self.error(
                    SemanticErrorKind::ExpectedKind {
                        needs: if copies {
                            "a List or an Array"
                        } else {
                            "a List"
                        },
                        found: found.clone(),
                    },
                    call.arguments[0].span(),
                );
            }

            if function == Extend {
                self.value_type(&call.arguments[1]);
            }

            return if copies { Type::Error } else { Type::Unit };
        };

        if matches!(function, Sort | Sorted) {
            let sortable = matches!(
                element,
                Type::I32 | Type::F32 | Type::String | Type::Char | Type::Error
            );

            if !sortable {
                self.error(
                    SemanticErrorKind::NotSortableElements { found },
                    call.arguments[0].span(),
                );
            }
        }

        if function == Extend {
            let expected = Type::List(Box::new(element.clone()));
            let other = &call.arguments[1];
            let given = self.check_against(other, &expected);
            let fits = match &given {
                Type::Array(inner, _) => element.matches(inner),
                _ => expected.matches(&given),
            };

            if !fits {
                self.error(
                    SemanticErrorKind::ArgumentTypeMismatch {
                        function: "extend".to_string(),
                        position: 2,
                        expected,
                        found: given,
                    },
                    other.span(),
                );
            }
        }

        result(element)
    }

    // `remove_at`, `try_remove_at`, `insert_at`, `contains`, `index_of` and `slice`.
    fn check_list_operation(&mut self, function: ValueFunction, call: &FunctionCall) -> Type {
        use ValueFunction::*;

        let name = match function {
            RemoveAt => "remove_at",
            TryRemoveAt => "try_remove_at",
            InsertAt => "insert_at",
            Contains => "contains",
            IndexOf => "index_of",
            _ => "slice",
        };
        let found = self.value_type(&call.arguments[0]);
        let first_span = call.arguments[0].span();

        // The element type of a List, or of an Array when the function reads only.
        let reads_only = matches!(function, Contains | IndexOf | Slice);
        let element = match &found {
            Type::List(element) => Some((**element).clone()),
            Type::Array(element, _) if reads_only => Some((**element).clone()),
            _ => None,
        };

        let is_text = found == Type::String && matches!(function, Contains | Slice);

        if element.is_none() && !is_text {
            if !found.is_error() {
                self.error(
                    SemanticErrorKind::ExpectedKind {
                        needs: if reads_only {
                            "a List or an Array"
                        } else {
                            "a List"
                        },
                        found: found.clone(),
                    },
                    first_span,
                );
            }

            // Still check the other arguments, so that their own mistakes are reported.
            for argument in &call.arguments[1..] {
                self.value_type(argument);
            }

            return match function {
                Contains => Type::Bool,
                InsertAt => Type::Unit,
                _ => Type::Error,
            };
        }

        match function {
            RemoveAt | TryRemoveAt => {
                self.check_integer_argument(name, call, 2);
                let element = element.unwrap_or(Type::Error);

                if function == RemoveAt {
                    element
                } else {
                    Type::Option(Box::new(element))
                }
            }
            InsertAt => {
                self.check_integer_argument(name, call, 2);
                let element = element.unwrap_or(Type::Error);
                let value = &call.arguments[2];
                let given = self.check_against(value, &element);

                if !element.matches(&given) {
                    self.error(
                        SemanticErrorKind::ArgumentTypeMismatch {
                            function: name.to_string(),
                            position: 3,
                            expected: element,
                            found: given,
                        },
                        value.span(),
                    );
                }

                Type::Unit
            }
            Contains | IndexOf => {
                let wanted = element.clone().unwrap_or(Type::String);

                if element.is_some() && !wanted.is_comparable() {
                    self.error(
                        SemanticErrorKind::NotComparableElements {
                            found: found.clone(),
                        },
                        first_span,
                    );
                }

                let value = &call.arguments[1];
                let given = self.check_against(value, &wanted);

                if !wanted.matches(&given) {
                    self.error(
                        SemanticErrorKind::ArgumentTypeMismatch {
                            function: name.to_string(),
                            position: 2,
                            expected: wanted,
                            found: given,
                        },
                        value.span(),
                    );
                }

                if function == Contains {
                    Type::Bool
                } else {
                    Type::Option(Box::new(Type::I32))
                }
            }
            _ => {
                self.check_integer_argument(name, call, 2);
                self.check_integer_argument(name, call, 3);

                match element {
                    Some(element) => Type::List(Box::new(element)),
                    None => Type::String,
                }
            }
        }
    }

    // The only argument must be of the kind `accepts` allows.
    fn check_kind(&mut self, call: &FunctionCall, needs: &'static str, accepts: fn(&Type) -> bool) {
        let found = self.single_argument(call);

        if !found.is_error() && !accepts(&found) {
            self.error(
                SemanticErrorKind::ExpectedKind { needs, found },
                call.arguments[0].span(),
            );
        }
    }

    // `unwrap(x)` and `unwrap_or(x, default)` for an Option or a Result.
    fn check_unwrap(&mut self, call: &FunctionCall, with_default: bool) -> Type {
        let found = self.value_type(&call.arguments[0]);

        let inner = match found {
            Type::Option(inner) | Type::Result(inner) => *inner,
            Type::Error => Type::Error,
            found => {
                self.error(
                    SemanticErrorKind::ExpectedKind {
                        needs: "an Option or a Result",
                        found,
                    },
                    call.arguments[0].span(),
                );

                Type::Error
            }
        };

        if with_default {
            let default = &call.arguments[1];
            let found = self.check_against(default, &inner);

            if !inner.matches(&found) {
                self.error(
                    SemanticErrorKind::ArgumentTypeMismatch {
                        function: "unwrap_or".to_string(),
                        position: 2,
                        expected: inner.clone(),
                        found,
                    },
                    default.span(),
                );
            }
        }

        inner
    }

    // The built-in a call names, if the name was not hidden by the program.
    fn value_function_of(&self, call: &FunctionCall) -> Option<ValueFunction> {
        let Expression::Identifier(callee) = call.callee.as_ref() else {
            return None;
        };

        match self.scopes.lookup(&callee.name)?.symbol {
            Entry::Builtin(Builtin::Value(function)) => Some(function),
            _ => None,
        }
    }

    // `none()`, `fail(...)`, `some(...)` and `ok(...)` where an Option or a Result is expected. 
    // Returns None when `expression` is not one of those.
    fn check_constructor(&mut self, expression: &Expression, expected: &Type) -> Option<Type> {
        let Expression::Call(call) = expression else {
            return None;
        };
        let function = self.value_function_of(call)?;

        match (function, expected, &call.arguments[..]) {
            (ValueFunction::Absent, Type::Option(_), []) => Some(expected.clone()),
            (ValueFunction::Failure, Type::Result(_), [message]) => {
                let found = self.value_type(message);

                self.expect(&Type::String, &found, message.span());

                Some(expected.clone())
            }
            (ValueFunction::Present, Type::Option(inner), [value])
            | (ValueFunction::Success, Type::Result(inner), [value]) => {
                let found = self.check_against(value, inner);

                self.expect(inner, &found, value.span());

                Some(expected.clone())
            }
            // After an earlier error, say nothing more about the constructor.
            (ValueFunction::Absent | ValueFunction::Failure, Type::Error, _) => Some(Type::Error),
            _ => None,
        }
    }

    // Whether the type of an expression comes from where it is used (`[]`, `none()`, `fail(...)`).
    fn needs_context(&self, expression: &Expression) -> bool {
        match expression {
            Expression::Array(_) => true,
            Expression::Call(call) => matches!(
                self.value_function_of(call),
                Some(ValueFunction::Absent | ValueFunction::Failure)
            ),
            _ => false,
        }
    }

    // A built-in with fixed parameter types (the argument count was checked already).
    fn check_signature(
        &mut self,
        function: &str,
        call: &FunctionCall,
        parameters: &[Type],
        result: Type,
    ) -> Type {
        for (index, (argument, expected)) in call.arguments.iter().zip(parameters).enumerate() {
            let found = self.check_against(argument, expected);

            if !expected.matches(&found) {
                self.error(
                    SemanticErrorKind::ArgumentTypeMismatch {
                        function: function.to_string(),
                        position: index + 1,
                        expected: expected.clone(),
                        found,
                    },
                    argument.span(),
                );
            }
        }

        result
    }

    // `append(xs, v)`: `xs` is a List and `v` has the type of its elements.
    fn check_append_call(&mut self, call: &FunctionCall) -> Type {
        let [list, value] = &call.arguments[..] else {
            return Type::Unit;
        };

        match self.value_type(list) {
            Type::List(element) => {
                let found = self.check_against(value, &element);

                if !element.matches(&found) {
                    self.error(
                        SemanticErrorKind::ArgumentTypeMismatch {
                            function: "append".to_string(),
                            position: 2,
                            expected: *element,
                            found,
                        },
                        value.span(),
                    );
                }
            }
            Type::Error => {
                self.value_type(value);
            }
            found => {
                self.value_type(value);
                self.error(SemanticErrorKind::ExpectedList { found }, list.span());
            }
        }

        Type::Unit
    }

    // A built-in whose arguments are all Strings (prompts, paths, file contents, numbers written as text). 
    // A wrong count is a name-resolution error.
    fn check_string_arguments(
        &mut self,
        function: &str,
        call: &FunctionCall,
        result: Type,
    ) -> Type {
        for (index, argument) in call.arguments.iter().enumerate() {
            let found = self.value_type(argument);

            if !Type::String.matches(&found) {
                self.error(
                    SemanticErrorKind::ArgumentTypeMismatch {
                        function: function.to_string(),
                        position: index + 1,
                        expected: Type::String,
                        found,
                    },
                    argument.span(),
                );
            }
        }

        result
    }

    // The type of the only argument. 
    // All arguments are checked; 
    // a wrong count is a name-resolution error, so with no argument there is nothing to report here.
    fn single_argument(&mut self, call: &FunctionCall) -> Type {
        let types: Vec<Type> = call
            .arguments
            .iter()
            .map(|argument| self.value_type(argument))
            .collect();

        types.into_iter().next().unwrap_or(Type::Error)
    }

    // `zeros(d1, d2, ...)` and `ones(d1, d2, ...)`: every dimension is an integer literal.
    fn check_tensor_constructor(&mut self, function: &'static str, call: &FunctionCall) -> Type {
        for argument in &call.arguments {
            self.value_type(argument);
        }

        let mut shape = Vec::new();

        for argument in &call.arguments {
            match constant_index(argument) {
                Some(value) if value >= 1 && value <= i32::MAX as i64 => shape.push(value as usize),
                Some(_) => {
                    self.error(SemanticErrorKind::InvalidTensorDimension, argument.span());

                    return Type::Error;
                }
                None => {
                    self.error(
                        SemanticErrorKind::InvalidTensorShapeArguments { function },
                        argument.span(),
                    );

                    return Type::Error;
                }
            }
        }

        if shape.is_empty() {
            self.error(
                SemanticErrorKind::InvalidTensorShapeArguments { function },
                call.span,
            );

            return Type::Error;
        }

        let elements = shape
            .iter()
            .fold(1usize, |total, d| total.saturating_mul(*d));

        if elements > MAX_CREATED_TENSOR_ELEMENTS {
            self.error(
                SemanticErrorKind::TensorTooLarge {
                    elements,
                    limit: MAX_CREATED_TENSOR_ELEMENTS,
                },
                call.span,
            );

            return Type::Error;
        }

        Type::Tensor(shape)
    }

    // `length(xs)` accepts an array, a list, a tensor or a String and gives an i32.
    fn check_length_call(&mut self, call: &FunctionCall) -> Type {
        for argument in &call.arguments {
            let found = self.value_type(argument);

            if !matches!(
                found,
                Type::Array(..) | Type::List(_) | Type::Tensor(_) | Type::String | Type::Error
            ) {
                self.error(SemanticErrorKind::ExpectedArray { found }, argument.span());
            }
        }

        Type::I32
    }
}

// What `t[i]` gives for a tensor of this shape: an f32 for a vector, otherwise a tensor with the first dimension removed.
fn tensor_row(shape: &[usize]) -> Type {
    if shape.len() == 1 {
        Type::F32
    } else {
        Type::Tensor(shape[1..].to_vec())
    }
}

// The value of an index written as a plain integer, such as `3` or `-1`.
fn constant_index(index: &Expression) -> Option<i64> {
    match index {
        Expression::Literal(LiteralExpression {
            value: Literal::Integer(value),
            ..
        }) => Some(*value),
        Expression::Unary(UnaryExpression {
            operator: UnaryOperator::Negate,
            operand,
            ..
        }) => match operand.as_ref() {
            Expression::Literal(LiteralExpression {
                value: Literal::Integer(value),
                ..
            }) => Some(-*value),
            _ => None,
        },
        _ => None,
    }
}

fn operator_text(operator: BinaryOperator) -> &'static str {
    match operator {
        BinaryOperator::Add => "+",
        BinaryOperator::Subtract => "-",
        BinaryOperator::Multiply => "*",
        BinaryOperator::Divide => "/",
        BinaryOperator::Modulo => "%",
        BinaryOperator::MatrixMultiply => "@",
        BinaryOperator::Equal => "is equal to",
        BinaryOperator::NotEqual => "is not equal to",
        BinaryOperator::Greater => "is greater than",
        BinaryOperator::Less => "is less than",
        BinaryOperator::GreaterEqual => "is at least",
        BinaryOperator::LessEqual => "is at most",
        BinaryOperator::And => "and",
        BinaryOperator::Or => "or",
    }
}

// A pattern reduced to what decides whether cases cover each other: a wildcard (a name or `_`), or a constructor with the patterns of its parts.
#[derive(Debug, Clone, PartialEq)]
enum Pat {
    Wild,
    Ctor(Ctor, Vec<Pat>),
}

#[derive(Debug, Clone, PartialEq)]
enum Ctor {
    Some,
    None,
    Ok,
    Fail,
    Tuple(usize),
    Struct,
}

// Whether the type is, or holds, one that could not be worked out. 
// Coverage is not judged then.
fn has_error(ty: &Type) -> bool {
    match ty {
        Type::Error => true,
        Type::Option(inner) | Type::Result(inner) => has_error(inner),
        Type::Tuple(items) => items.iter().any(has_error),
        Type::Struct(info) => info.fields.iter().any(|(_, field)| has_error(field)),
        _ => false,
    }
}

// All the constructors a value of this type can have. 
// Empty when that is not known.
fn all_ctors(ty: &Type) -> Vec<Ctor> {
    match ty {
        Type::Option(_) => vec![Ctor::Some, Ctor::None],
        Type::Result(_) => vec![Ctor::Ok, Ctor::Fail],
        Type::Tuple(items) => vec![Ctor::Tuple(items.len())],
        Type::Struct(_) => vec![Ctor::Struct],
        _ => Vec::new(),
    }
}

// The types of the parts of a constructor of `ty`.
fn ctor_fields(ctor: &Ctor, ty: &Type) -> Vec<Type> {
    match (ctor, ty) {
        (Ctor::Some, Type::Option(inner)) | (Ctor::Ok, Type::Result(inner)) => {
            vec![(**inner).clone()]
        }
        (Ctor::Fail, _) => vec![Type::String],
        (Ctor::Tuple(_), Type::Tuple(items)) => items.clone(),
        (Ctor::Struct, Type::Struct(info)) => {
            info.fields.iter().map(|(_, ty)| ty.clone()).collect()
        }
        _ => Vec::new(),
    }
}

// The pattern as constructors and wildcards. 
// The pattern must already fit `ty`.
fn normalize(pattern: &Pattern, ty: &Type) -> Pat {
    match (&pattern.kind, ty) {
        (PatternKind::None, _) => Pat::Ctor(Ctor::None, Vec::new()),
        (PatternKind::Some(inner), Type::Option(value)) => {
            Pat::Ctor(Ctor::Some, vec![normalize(inner, value)])
        }
        (PatternKind::Ok(inner), Type::Result(value)) => {
            Pat::Ctor(Ctor::Ok, vec![normalize(inner, value)])
        }
        (PatternKind::Fail(inner), _) => {
            Pat::Ctor(Ctor::Fail, vec![normalize(inner, &Type::String)])
        }
        (PatternKind::Tuple(items), Type::Tuple(types)) => Pat::Ctor(
            Ctor::Tuple(items.len()),
            items
                .iter()
                .zip(types)
                .map(|(item, ty)| normalize(item, ty))
                .collect(),
        ),
        (PatternKind::Struct { fields, .. }, Type::Struct(info)) => Pat::Ctor(
            Ctor::Struct,
            info.fields
                .iter()
                .map(|(name, field_type)| {
                    match fields.iter().find(|field| field.name.name == *name) {
                        Some(field) => normalize(&field.pattern, field_type),
                        None => Pat::Wild,
                    }
                })
                .collect(),
        ),
        _ => Pat::Wild,
    }
}

// Keeps the rows that start with `ctor` (without it) and those that start with a wildcard (with `arity` wildcards in its place).
fn specialize(matrix: &[Vec<Pat>], ctor: &Ctor, arity: usize) -> Vec<Vec<Pat>> {
    let mut rows = Vec::new();

    for row in matrix {
        match &row[0] {
            Pat::Ctor(head, parts) if head == ctor => {
                let mut next = parts.clone();

                next.extend_from_slice(&row[1..]);
                rows.push(next);
            }
            Pat::Ctor(..) => {}
            Pat::Wild => {
                let mut next = vec![Pat::Wild; arity];

                next.extend_from_slice(&row[1..]);
                rows.push(next);
            }
        }
    }

    rows
}

// Whether some value matches the pattern vector `query` and none of the rows of `matrix`.
// With a wildcard query this asks whether the rows leave anything out; with a case as the query it asks whether the case can ever run. Types decide when every constructor has been seen.
fn useful(matrix: &[Vec<Pat>], types: &[Type], query: &[Pat]) -> bool {
    let Some(ty) = types.first() else {
        return matrix.is_empty();
    };

    match &query[0] {
        Pat::Ctor(ctor, parts) => {
            let mut next_types = ctor_fields(ctor, ty);
            let rows = specialize(matrix, ctor, next_types.len());
            let mut next_query = parts.clone();

            next_types.extend_from_slice(&types[1..]);
            next_query.extend_from_slice(&query[1..]);

            useful(&rows, &next_types, &next_query)
        }
        Pat::Wild => {
            let all = all_ctors(ty);
            let seen: Vec<&Ctor> = matrix
                .iter()
                .filter_map(|row| match &row[0] {
                    Pat::Ctor(ctor, _) => Some(ctor),
                    Pat::Wild => None,
                })
                .collect();

            if !all.is_empty() && all.iter().all(|ctor| seen.contains(&ctor)) {
                return all.iter().any(|ctor| {
                    let mut next_types = ctor_fields(ctor, ty);
                    let rows = specialize(matrix, ctor, next_types.len());
                    let mut next_query = vec![Pat::Wild; next_types.len()];

                    next_types.extend_from_slice(&types[1..]);
                    next_query.extend_from_slice(&query[1..]);

                    useful(&rows, &next_types, &next_query)
                });
            }

            // Some constructor is missing from the first column: only the rows that start with a wildcard can cover the values that have it.
            let rows: Vec<Vec<Pat>> = matrix
                .iter()
                .filter(|row| row[0] == Pat::Wild)
                .map(|row| row[1..].to_vec())
                .collect();

            useful(&rows, &types[1..], &query[1..])
        }
    }
}

// True for a type whose literals need the expected type to be known: `List`, `Option` and `Result`, or an array of them.
fn holds_container(ty: &Type) -> bool {
    match ty {
        Type::List(_) | Type::Option(_) | Type::Result(_) => true,
        Type::Array(element, _) => holds_container(element),
        _ => false,
    }
}