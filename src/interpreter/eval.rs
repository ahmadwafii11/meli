use std::cmp::Ordering;
use std::collections::HashMap;
use std::io::{BufRead, Read, Write};
use std::rc::{Rc, Weak};

use super::error::{RuntimeError, RuntimeErrorKind};
use super::scope::{Binding, BuiltinFunction, Scope, ValueFunction};
use super::value::{Closure, StructValue, Value};
use super::MAX_CALL_DEPTH;

use crate::ast::*;
use crate::span::Span;

type Result<T> = std::result::Result<T, RuntimeError>;

// What a statement did: finished normally, or executed `return`.
enum Flow {
    Normal,
    Return(Value),

    // `break` and `continue` travel up to the innermost loop.
    Break,
    Continue,
}

pub fn run_program(program: &Program, input: &mut dyn BufRead, output: &mut dyn Write) -> Result<()> {
    let mut interpreter = Interpreter {input, output, depth: 0, structs: HashMap::new()};

    for statement in &program.statements {
        if let Statement::StructDefinition(definition) = statement {
            interpreter.structs.insert(
                definition.name.name.clone(),
                definition
                    .fields
                    .iter()
                    .map(|field| field.name.name.clone())
                    .collect(),
            );
        }
    }

    // Built-in functions live in a scope outside the program's, so a program can hide them.
    let prelude = Scope::new(None);

    for (name, builtin) in [
        ("length", BuiltinFunction::Length),
        ("text", BuiltinFunction::Text),
        ("zeros", BuiltinFunction::Zeros),
        ("ones", BuiltinFunction::Ones),
        ("transpose", BuiltinFunction::Transpose),
        ("sum", BuiltinFunction::Sum),
        ("relu", BuiltinFunction::Relu),
        ("exp", BuiltinFunction::Exp),
        ("ask", BuiltinFunction::Ask),
        ("to_i32", BuiltinFunction::ToI32),
        ("to_f32", BuiltinFunction::ToF32),
        ("read_file", BuiltinFunction::ReadFile),
        ("write_file", BuiltinFunction::WriteFile),
        ("append_file", BuiltinFunction::AppendFile),
        ("file_exists", BuiltinFunction::FileExists),
        ("append", BuiltinFunction::Append),
        ("split", BuiltinFunction::Split),
        ("join", BuiltinFunction::Join),
        ("lines", BuiltinFunction::Lines),
        ("read_lines", BuiltinFunction::ReadLines),
        ("write_lines", BuiltinFunction::WriteLines),
    ] {
        prelude.declare(name, Binding::Builtin(builtin));
    }

    for (name, function) in [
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
    ] {
        prelude.declare(name, Binding::Builtin(BuiltinFunction::Value(function)));
    }

    let globals = Scope::new(Some(prelude));

    interpreter.exec_block(&program.statements, &globals)?;

    Ok(())
}

struct Interpreter<'o> {
    input: &'o mut dyn BufRead,
    output: &'o mut dyn Write,
    depth: usize, // The number of function calls currently in progress.
    structs: HashMap<String, Vec<String>>, // The fields of each struct in the order of its definition.
}

fn internal(message: &'static str, span: Span) -> RuntimeError {
    RuntimeError::new(RuntimeErrorKind::Internal { message }, span)
}

fn error(kind: RuntimeErrorKind, span: Span) -> RuntimeError {
    RuntimeError::new(kind, span)
}

impl<'o> Interpreter<'o> {
    // Runs a list of statements in `scope`. 
    // Functions are declared first, so they can be called before their definition.
    fn exec_block<'a>(
        &mut self,
        statements: &'a [Statement],
        scope: &Rc<Scope<'a>>,
    ) -> Result<Flow> {
        for statement in statements {
            if let Statement::FunctionDefinition(function) = statement {
                scope.declare(
                    &function.name.name,
                    Binding::Function {
                        definition: function,
                        scope: Rc::downgrade(scope),
                    },
                );
            }
        }

        for statement in statements {
            match self.exec_statement(statement, scope)? {
                Flow::Normal => {}
                other => return Ok(other), // Return, Break and Continue end the block and go on to the caller.
            }
        }

        Ok(Flow::Normal)
    }

    fn exec_statement<'a>(
        &mut self,
        statement: &'a Statement,
        scope: &Rc<Scope<'a>>,
    ) -> Result<Flow> {
        match statement {
            Statement::VariableDeclaration(node) => {
                let value = self.eval(&node.value, scope)?;

                scope.declare(&node.name.name, Binding::Value(value));
            }
            Statement::ConstantDeclaration(node) => {
                let value = self.eval(&node.value, scope)?;

                scope.declare(&node.name.name, Binding::Value(value));
            }
            Statement::Destructuring(node) => {
                let value = self.eval(&node.value, scope)?;
                let mut bound = Vec::new();

                if !bind_pattern(&node.pattern, &value, &mut bound) {
                    return Err(internal("the pattern does not fit the value", node.span));
                }

                for (name, item) in bound {
                    scope.declare(&name, Binding::Value(item));
                }
            }
            Statement::Assignment(node) => self.exec_assignment(node, scope)?,
            // Declared when the enclosing block started.
            Statement::FunctionDefinition(_) | Statement::StructDefinition(_) => {}
            Statement::Conditional(node) => {
                for branch in &node.branches {
                    if self.eval_bool(&branch.condition, scope)? {
                        let inner = Scope::new(Some(scope.clone()));

                        return self.exec_block(&branch.body.statements, &inner);
                    }
                }

                if let Some(body) = &node.else_body {
                    let inner = Scope::new(Some(scope.clone()));

                    return self.exec_block(&body.statements, &inner);
                }
            }
            Statement::Match(node) => {
                let value = self.eval(&node.scrutinee, scope)?;

                for case in &node.cases {
                    let mut bound = Vec::new();

                    if !bind_pattern(&case.pattern, &value, &mut bound) {
                        continue;
                    }

                    let inner = Scope::new(Some(scope.clone()));

                    for (name, item) in bound {
                        inner.declare(&name, Binding::Value(item));
                    }

                    return self.exec_block(&case.body.statements, &inner);
                }

                return Err(internal("no case of the match fits the value", node.span));
            }
            Statement::ForLoop(node) => {
                match self.eval(&node.iterable, scope)? {
                    // A range is walked number by number, never stored.
                    Value::Range { start, end } => {
                        for number in start..end {
                            match self.exec_iteration(node, Value::I32(number), scope)? {
                                Flow::Normal | Flow::Continue => {}
                                Flow::Break => break,
                                Flow::Return(value) => return Ok(Flow::Return(value)),
                            }
                        }
                    }
                    // Holding the array keeps what the loop visits fixed, even if the
                    // body changes the variable: the first change makes a private copy.
                    Value::Array(items) => {
                        for item in items.iter() {
                            match self.exec_iteration(node, item.clone(), scope)? {
                                Flow::Normal | Flow::Continue => {}
                                Flow::Break => break,
                                Flow::Return(value) => return Ok(Flow::Return(value)),
                            }
                        }
                    }
                    _ => {
                        return Err(internal(
                            "only a range or an array can be repeated over",
                            node.span,
                        ))
                    }
                }
            }
            Statement::WhileLoop(node) => {
                while self.eval_bool(&node.condition, scope)? {
                    let inner = Scope::new(Some(scope.clone()));

                    match self.exec_block(&node.body.statements, &inner)? {
                        Flow::Normal | Flow::Continue => {}
                        Flow::Break => break,
                        Flow::Return(value) => return Ok(Flow::Return(value)),
                    }
                }
            }
            Statement::Break(_) => return Ok(Flow::Break),
            Statement::Continue(_) => return Ok(Flow::Continue),
            Statement::Return(node) => {
                let value = match &node.value {
                    Some(expression) => self.eval(expression, scope)?,
                    None => Value::Unit,
                };

                return Ok(Flow::Return(value));
            }
            Statement::Show(node) => {
                let value = self.eval(&node.value, scope)?;

                writeln!(self.output, "{value}").map_err(|io_error| {
                    error(
                        RuntimeErrorKind::OutputFailed {
                            message: io_error.to_string(),
                        },
                        node.span,
                    )
                })?;
            }
            Statement::Import(node) => {
                let name = &node.path[0].name;

                if !scope.has_local(name) {
                    scope.declare(name, Binding::Module);
                }
            }
            Statement::Expression(node) => {
                self.eval(&node.expression, scope)?;
            }
        }

        Ok(Flow::Normal)
    }

    // One pass of a `repeat for each` loop, in a scope of its own.
    fn exec_iteration<'a>(
        &mut self,
        node: &'a ForLoop,
        item: Value,
        scope: &Rc<Scope<'a>>,
    ) -> Result<Flow> {
        let inner = Scope::new(Some(scope.clone()));

        match &node.target {
            LoopTarget::Variable(name) => inner.declare(&name.name, Binding::Value(item)),
            LoopTarget::Pattern(pattern) => {
                let mut bound = Vec::new();

                if !bind_pattern(pattern, &item, &mut bound) {
                    return Err(internal("the pattern does not fit the item", node.span));
                }

                for (name, part) in bound {
                    inner.declare(&name, Binding::Value(part));
                }
            }
        }

        self.exec_block(&node.body.statements, &inner)
    }

    // `set x to v`, `set xs[i][j] to v` and `set p.items[i].name to v`
    fn exec_assignment<'a>(&mut self, node: &'a Assignment, scope: &Rc<Scope<'a>>) -> Result<()> {
        let mut steps = Vec::with_capacity(node.path.len());

        for accessor in &node.path {
            match accessor {
                Accessor::Index(index) => match self.eval(index, scope)? {
                    Value::I32(number) => steps.push(Step::Index(number)),
                    _ => return Err(internal("an index is not an integer", index.span())),
                },
                Accessor::Field(field) => steps.push(Step::Field(field.name.clone())),
            }
        }

        let value = self.eval(&node.value, scope)?;

        if steps.is_empty() {
            if scope.assign(&node.target.name, value) {
                return Ok(());
            }

            return Err(internal("assignment to an unknown variable", node.span));
        }

        let result = scope.update(&node.target.name, |slot| set_element(slot, &steps, value));

        match result {
            Some(Ok(())) => Ok(()),
            Some(Err(ElementError::OutOfBounds { index, length })) => Err(error(
                RuntimeErrorKind::IndexOutOfBounds { index, length },
                node.target.span,
            )),
            Some(Err(ElementError::WrongKind)) => Err(internal(
                "a step does not fit the value it is applied to",
                node.span,
            )),
            None => Err(internal("assignment to an unknown variable", node.span)),
        }
    }

    // The variable and the evaluated steps of a place such as `xs`, `rows[i][j]` or `p.items`.
    fn eval_place<'a>(
        &mut self,
        target: &'a Expression,
        scope: &Rc<Scope<'a>>,
    ) -> Result<(String, Vec<Step>)> {
        let Some((root, place_steps)) = target.as_place() else {
            return Err(internal("a list variable was expected", target.span()));
        };

        let mut steps = Vec::with_capacity(place_steps.len());

        for step in place_steps {
            match step {
                PlaceStep::Index(index) => match self.eval(index, scope)? {
                    Value::I32(number) => steps.push(Step::Index(number)),
                    _ => return Err(internal("an index is not an integer", index.span())),
                },
                PlaceStep::Field(field) => steps.push(Step::Field(field.name.clone())),
            }
        }

        Ok((root.name.clone(), steps))
    }

    fn eval_bool<'a>(&mut self, expression: &'a Expression, scope: &Rc<Scope<'a>>) -> Result<bool> {
        match self.eval(expression, scope)? {
            Value::Bool(value) => Ok(value),
            _ => Err(internal("a condition is not a bool", expression.span())),
        }
    }

    fn eval<'a>(&mut self, expression: &'a Expression, scope: &Rc<Scope<'a>>) -> Result<Value> {
        match expression {
            Expression::Literal(node) => eval_literal(node),
            Expression::Identifier(node) => match scope.get(&node.name) {
                Some(Binding::Value(value)) => Ok(value),
                Some(Binding::Function { .. }) => Ok(Value::Function(node.name.clone())),
                Some(_) => Err(internal("a module or built-in used as a value", node.span)),
                None => Err(error(
                    RuntimeErrorKind::UninitializedName {
                        name: node.name.clone(),
                    },
                    node.span,
                )),
            },
            Expression::Unary(node) => self.eval_unary(node, scope),
            Expression::Binary(node) => self.eval_binary(node, scope),
            Expression::Call(node) => self.eval_call(node, scope),
            Expression::Grouping(node) => self.eval(&node.expression, scope),
            Expression::Tuple(node) => {
                let mut items = Vec::with_capacity(node.elements.len());

                for element in &node.elements {
                    items.push(self.eval(element, scope)?);
                }

                Ok(Value::Tuple(Rc::new(items)))
            }
            Expression::Field(node) => {
                let target = self.eval(&node.target, scope)?;

                match target {
                    Value::Struct(value) => value
                        .fields
                        .iter()
                        .find(|(name, _)| *name == node.field.name)
                        .map(|(_, field)| field.clone())
                        .ok_or_else(|| internal("a struct has no such field", node.span)),
                    Value::Tuple(items) => node
                        .field
                        .name
                        .parse::<usize>()
                        .ok()
                        .and_then(|position| items.get(position).cloned())
                        .ok_or_else(|| internal("a tuple has no such position", node.span)),
                    _ => Err(internal("only a struct or a tuple has fields", node.span)),
                }
            }
            Expression::Struct(node) => {
                let Some(order) = self.structs.get(&node.name.name).cloned() else {
                    return Err(internal("an unknown struct", node.span));
                };

                // The values are computed in the order they are written ...
                let mut given: Vec<(String, Value)> = Vec::with_capacity(node.fields.len());

                for field in &node.fields {
                    given.push((field.name.name.clone(), self.eval(&field.value, scope)?));
                }

                // ... and stored in the order of the definition.
                let mut fields = Vec::with_capacity(order.len());

                for name in order {
                    let Some(position) = given.iter().position(|(given, _)| *given == name) else {
                        return Err(internal("a struct field has no value", node.span));
                    };

                    fields.push((name, given.swap_remove(position).1));
                }

                Ok(Value::Struct(Rc::new(StructValue {
                    name: node.name.name.clone(),
                    fields,
                })))
            }
            Expression::Range(node) => {
                let start = self.eval(&node.start, scope)?;
                let end = self.eval(&node.end, scope)?;

                match (start, end) {
                    (Value::I32(start), Value::I32(end)) => Ok(Value::Range { start, end }),
                    _ => Err(internal("range bounds are not integers", node.span)),
                }
            }
            Expression::Index(node) => {
                let target = self.eval(&node.target, scope)?;
                let index = self.eval(&node.index, scope)?;

                match (target, index) {
                    (Value::Array(items), Value::I32(number)) => element_at(&items, number)
                        .ok_or_else(|| {
                            error(
                                RuntimeErrorKind::IndexOutOfBounds {
                                    index: number,
                                    length: items.len(),
                                },
                                node.span,
                            )
                        }),
                    _ => Err(internal(
                        "only an array can be indexed by an integer",
                        node.span,
                    )),
                }
            }
            Expression::Lambda(node) => {
                let mut names = Vec::new();

                match &node.body {
                    LambdaBody::Expression(body) => collect_names(body, &mut names),
                    LambdaBody::Block(block) => collect_block_names(&block.statements, &mut names),
                }

                let mut captured: Vec<(String, Value)> = Vec::new();

                for name in names {
                    let is_parameter = node.parameters.iter().any(|p| p.name.name == name);
                    let is_itself = node.name.as_ref().is_some_and(|own| own.name == name);

                    if is_parameter || is_itself || captured.iter().any(|(known, _)| *known == name)
                    {
                        continue;
                    }

                    // Functions are found by name wherever they are called; only variables and constants are copied.
                    if let Some(Binding::Value(value)) = scope.get(&name) {
                        captured.push((name, value));
                    }
                }

                let key = std::ptr::from_ref::<LambdaExpression>(node) as usize;

                scope.global().register_lambda(key, node);

                Ok(Value::Closure(Rc::new(Closure {
                    lambda: key,
                    name: node.name.as_ref().map(|own| own.name.clone()),
                    captured,
                })))
            }
            Expression::Interpolated(node) => {
                let mut text = String::new();

                for part in &node.parts {
                    match part {
                        StringPart::Text(literal) => text.push_str(literal),
                        StringPart::Expression(expression) => {
                            match self.eval(expression, scope)? {
                                Value::Range { .. } | Value::Unit => {
                                    return Err(internal("this value has no text form", node.span))
                                }
                                value => text.push_str(&value.to_string()),
                            }
                        }
                    }

                    if text.len() > MAX_STRING_BYTES {
                        return checked_text(text, node.span);
                    }
                }

                Ok(Value::String(text))
            }
            Expression::Array(node) => {
                let mut items = Vec::with_capacity(node.elements.len());

                for element in &node.elements {
                    items.push(self.eval(element, scope)?);
                }

                Ok(Value::Array(Rc::new(items)))
            }
        }
    }

    fn eval_unary<'a>(
        &mut self,
        node: &'a UnaryExpression,
        scope: &Rc<Scope<'a>>,
    ) -> Result<Value> {
        // `-2147483648` is the one literal whose digits alone do not fit in an i32.
        if node.operator == UnaryOperator::Negate {
            if let Expression::Literal(LiteralExpression {
                value: Literal::Integer(value),
                ..
            }) = node.operand.as_ref()
            {
                if *value == i64::from(i32::MAX) + 1 {
                    return Ok(Value::I32(i32::MIN));
                }
            }
        }

        let operand = self.eval(&node.operand, scope)?;

        match (node.operator, operand) {
            (UnaryOperator::Negate, Value::I32(value)) => value
                .checked_neg()
                .map(Value::I32)
                .ok_or_else(|| error(RuntimeErrorKind::IntegerOverflow, node.span)),
            (UnaryOperator::Negate, Value::F32(value)) => Ok(Value::F32(-value)),
            (UnaryOperator::Negate, tensor @ Value::Array(_)) => negate_tensor(&tensor)
                .ok_or_else(|| internal("invalid operand for a unary operator", node.span)),
            (UnaryOperator::Not, Value::Bool(value)) => Ok(Value::Bool(!value)),
            _ => Err(internal("invalid operand for a unary operator", node.span)),
        }
    }

    fn eval_binary<'a>(
        &mut self,
        node: &'a BinaryExpression,
        scope: &Rc<Scope<'a>>,
    ) -> Result<Value> {
        // `and` and `or` skip the right side when the left side already decides the result.
        if matches!(node.operator, BinaryOperator::And | BinaryOperator::Or) {
            let left = self.eval_bool(&node.left, scope)?;

            return match (node.operator, left) {
                (BinaryOperator::And, false) => Ok(Value::Bool(false)),
                (BinaryOperator::Or, true) => Ok(Value::Bool(true)),
                _ => Ok(Value::Bool(self.eval_bool(&node.right, scope)?)),
            };
        }

        let left = self.eval(&node.left, scope)?;
        let right = self.eval(&node.right, scope)?;

        binary_operation(node.operator, left, right, node.span)
    }

    fn eval_call<'a>(&mut self, node: &'a FunctionCall, scope: &Rc<Scope<'a>>) -> Result<Value> {
        let Expression::Identifier(callee) = node.callee.as_ref() else {
            let function = self.eval(&node.callee, scope)?; // `functions[0](3)`: the callee is any expression with a function value.
            let arguments = self.eval_arguments(node, scope)?;

            return self.call_value(&function, arguments, scope, node.span);
        };

        let (definition, defining_scope) = match scope.get(&callee.name) {
            Some(Binding::Function { definition, scope }) => (definition, scope),
            Some(Binding::Value(function @ (Value::Function(_) | Value::Closure(_)))) => {
                let arguments = self.eval_arguments(node, scope)?;

                return self.call_value(&function, arguments, scope, node.span);
            }
            Some(Binding::Builtin(BuiltinFunction::Value(function))) => {
                return self.eval_value_function(function, node, scope);
            }
            Some(Binding::Builtin(BuiltinFunction::Length)) => {
                return self.eval_length(node, scope);
            }
            Some(Binding::Builtin(BuiltinFunction::Text)) => {
                return self.eval_text(node, scope);
            }
            Some(Binding::Builtin(
                builtin @ (BuiltinFunction::Append
                | BuiltinFunction::Split
                | BuiltinFunction::Join
                | BuiltinFunction::Lines
                | BuiltinFunction::ReadLines
                | BuiltinFunction::WriteLines),
            )) => {
                return self.eval_list_builtin(builtin, node, scope);
            }
            Some(Binding::Builtin(
                builtin @ (BuiltinFunction::Ask
                | BuiltinFunction::ToI32
                | BuiltinFunction::ToF32
                | BuiltinFunction::ReadFile
                | BuiltinFunction::WriteFile
                | BuiltinFunction::AppendFile
                | BuiltinFunction::FileExists),
            )) => {
                return self.eval_io_builtin(builtin, node, scope);
            }
            Some(Binding::Builtin(builtin)) => {
                return self.eval_tensor_builtin(builtin, node, scope);
            }
            _ => return Err(internal("the callee is not a function", callee.span)),
        };

        // Arguments are evaluated in the caller's scope, from left to right.
        let arguments = self.eval_arguments(node, scope)?;

        self.call_function(definition, defining_scope, arguments, node.span)
    }

    fn eval_arguments<'a>(
        &mut self,
        node: &'a FunctionCall,
        scope: &Rc<Scope<'a>>,
    ) -> Result<Vec<Value>> {
        let mut arguments = Vec::with_capacity(node.arguments.len());

        for argument in &node.arguments {
            arguments.push(self.eval(argument, scope)?);
        }

        Ok(arguments)
    }

    // Calls a function that was given as a value.
    fn call_value<'a>(
        &mut self,
        function: &Value,
        arguments: Vec<Value>,
        scope: &Rc<Scope<'a>>,
        span: Span,
    ) -> Result<Value> {
        if let Value::Closure(closure) = function {
            return self.call_closure(closure, arguments, scope, span);
        }

        let Value::Function(name) = function else {
            return Err(internal("a value that is not a function was called", span));
        };
        let Some((definition, defining_scope)) = scope.get_function(name) else {
            return Err(internal("a function value has no definition", span));
        };

        self.call_function(definition, defining_scope, arguments, span)
    }

    fn call_closure<'a>(
        &mut self,
        closure: &Rc<Closure>,
        arguments: Vec<Value>,
        scope: &Rc<Scope<'a>>,
        span: Span,
    ) -> Result<Value> {
        if self.depth >= MAX_CALL_DEPTH {
            return Err(error(
                RuntimeErrorKind::StackOverflow {
                    limit: MAX_CALL_DEPTH,
                },
                span,
            ));
        }

        // The body sees the program's functions, the copied variables and its parameters, but not the variables of whoever calls it.
        let global = scope.global();
        let Some(lambda) = global.get_lambda(closure.lambda) else {
            return Err(internal("a closure has no lambda", span));
        };
        let copies = Scope::new(Some(global));

        for (name, value) in &closure.captured {
            copies.declare(name, Binding::Value(value.clone()));
        }

        // A named lambda finds itself by its name, which is how it recurses.
        if let Some(name) = &closure.name {
            copies.declare(name, Binding::Value(Value::Closure(Rc::clone(closure))));
        }

        let call_scope = Scope::new(Some(copies));

        for (parameter, value) in lambda.parameters.iter().zip(arguments) {
            call_scope.declare(&parameter.name.name, Binding::Value(value));
        }

        self.depth += 1;
        let result = match &lambda.body {
            LambdaBody::Expression(body) => self.eval(body, &call_scope),
            LambdaBody::Block(block) => match self.exec_block(&block.statements, &call_scope) {
                Ok(Flow::Return(value)) => Ok(value),
                Ok(Flow::Normal) => Ok(Value::Unit),
                // Name resolution does not let a loop statement leave its lambda.
                Ok(Flow::Break | Flow::Continue) => {
                    Err(internal("`break` or `continue` outside a loop", span))
                }
                Err(error) => Err(error),
            },
        };
        self.depth -= 1;

        result
    }

    fn call_function<'a>(
        &mut self,
        definition: &'a FunctionDefinition,
        defining_scope: Weak<Scope<'a>>,
        arguments: Vec<Value>,
        span: Span,
    ) -> Result<Value> {
        if self.depth >= MAX_CALL_DEPTH {
            return Err(error(
                RuntimeErrorKind::StackOverflow {
                    limit: MAX_CALL_DEPTH,
                },
                span,
            ));
        }

        let Some(defining_scope) = defining_scope.upgrade() else {
            return Err(internal("a function outlived its scope", span));
        };

        // The body sees the scope the function was defined in, not the caller's.
        let call_scope = Scope::new(Some(defining_scope));

        for (parameter, value) in definition.parameters.iter().zip(arguments) {
            call_scope.declare(&parameter.name.name, Binding::Value(value));
        }

        self.depth += 1;
        let flow = self.exec_block(&definition.body.statements, &call_scope);
        self.depth -= 1;

        match flow? {
            Flow::Return(value) => Ok(value),
            Flow::Normal => Ok(Value::Unit),
            // Name resolution does not let a loop statement leave its function.
            Flow::Break | Flow::Continue => {
                Err(internal("`break` or `continue` outside a loop", span))
            }
        }
    }
}

impl<'o> Interpreter<'o> {
    // `sort_by` (a key function) or `sort_with` (a comparison function). Stable. The ordering function runs user code, so a runtime error in it stops the sort.
    fn sort_by_function<'a>(
        &mut self,
        items: Vec<Value>,
        by_key: bool,
        ordering: &Value,
        scope: &Rc<Scope<'a>>,
        span: Span,
    ) -> Result<Vec<Value>> {
        if by_key {
            let mut keyed = Vec::with_capacity(items.len());

            for item in items {
                let key = self.call_value(ordering, vec![item.clone()], scope, span)?;

                keyed.push((key, item));
            }

            keyed.sort_by(|a, b| compare_keys(&a.0, &b.0));

            return Ok(keyed.into_iter().map(|(_, item)| item).collect());
        }

        self.merge_sort(items, ordering, scope, span)
    }

    fn merge_sort<'a>(
        &mut self,
        mut items: Vec<Value>,
        compare: &Value,
        scope: &Rc<Scope<'a>>,
        span: Span,
    ) -> Result<Vec<Value>> {
        if items.len() <= 1 {
            return Ok(items);
        }

        let right = items.split_off(items.len() / 2);
        let left = self.merge_sort(items, compare, scope, span)?;
        let right = self.merge_sort(right, compare, scope, span)?;
        let mut merged = Vec::with_capacity(left.len() + right.len());
        let mut left = left.into_iter().peekable();
        let mut right = right.into_iter().peekable();

        while let (Some(a), Some(b)) = (left.peek(), right.peek()) {
            let order = self.call_value(compare, vec![a.clone(), b.clone()], scope, span)?;
            let Value::I32(order) = order else {
                return Err(internal("a comparison did not return an integer", span));
            };

            // The left item stays first unless the right one is strictly smaller.
            if order <= 0 {
                merged.extend(left.next());
            } else {
                merged.extend(right.next());
            }
        }

        merged.extend(left);
        merged.extend(right);

        Ok(merged)
    }
}

impl<'o> Interpreter<'o> {
    // `zeros`, `ones`, `transpose`, `sum`, `relu` and `exp`. 
    // The checker has already fixed the argument count and kinds, so a mismatch here is an interpreter bug.
    fn eval_tensor_builtin<'a>(
        &mut self,
        builtin: BuiltinFunction,
        node: &'a FunctionCall,
        scope: &Rc<Scope<'a>>,
    ) -> Result<Value> {
        let mut arguments = Vec::with_capacity(node.arguments.len());

        for argument in &node.arguments {
            arguments.push(self.eval(argument, scope)?);
        }

        let bad = || internal("invalid arguments for a built-in function", node.span);

        match (builtin, &arguments[..]) {
            (BuiltinFunction::Zeros | BuiltinFunction::Ones, dimensions)
                if !dimensions.is_empty() =>
            {
                let fill = if builtin == BuiltinFunction::Ones {
                    1.0
                } else {
                    0.0
                };
                let mut shape = Vec::with_capacity(dimensions.len());

                for dimension in dimensions {
                    match dimension {
                        Value::I32(value) if *value >= 1 => shape.push(*value as usize),
                        _ => return Err(bad()),
                    }
                }

                Ok(filled_tensor(&shape, fill))
            }
            (BuiltinFunction::Transpose, [matrix]) => transpose(matrix).ok_or_else(bad),
            (BuiltinFunction::Sum, [Value::Array(items)]) if items.is_empty() => {
                Err(error(RuntimeErrorKind::EmptySum, node.span))
            }
            (BuiltinFunction::Sum, [Value::Array(items)])
                if matches!(items.first(), Some(Value::I32(_))) =>
            {
                let mut total = 0_i32;

                for item in items.iter() {
                    let Value::I32(number) = item else {
                        return Err(bad());
                    };

                    total = total
                        .checked_add(*number)
                        .ok_or_else(|| error(RuntimeErrorKind::IntegerOverflow, node.span))?;
                }

                Ok(Value::I32(total))
            }
            (BuiltinFunction::Sum, [tensor]) => {
                let mut total = 0.0_f32;

                if !add_all(tensor, &mut total) {
                    return Err(bad());
                }

                Ok(Value::F32(total))
            }
            (BuiltinFunction::Relu, [value]) => {
                map_tensor(value, &|x| if x < 0.0 { 0.0 } else { x }).ok_or_else(bad)
            }
            (BuiltinFunction::Exp, [value]) => map_tensor(value, &f32::exp).ok_or_else(bad),
            _ => Err(bad()),
        }
    }

    // `some`, `none`, `ok`, `fail`, `unwrap`, the `try_...` functions, `first`, `last` and `pop`.
    fn eval_value_function<'a>(
        &mut self,
        function: ValueFunction,
        node: &'a FunctionCall,
        scope: &Rc<Scope<'a>>,
    ) -> Result<Value> {
        use ValueFunction::*;

        let span = node.span;

        // The `try_...` functions run the plain function and turn a failure into a value.
        let (plain, io) = match function {
            TryToI32 => (BuiltinFunction::ToI32, true),
            TryToF32 => (BuiltinFunction::ToF32, true),
            TryAsk => (BuiltinFunction::Ask, true),
            TryReadFile => (BuiltinFunction::ReadFile, true),
            TryWriteFile => (BuiltinFunction::WriteFile, true),
            TryAppendFile => (BuiltinFunction::AppendFile, true),
            TryReadLines => (BuiltinFunction::ReadLines, false),
            TryWriteLines => (BuiltinFunction::WriteLines, false),
            _ => (BuiltinFunction::Length, false),
        };

        if matches!(
            function,
            TryToI32
                | TryToF32
                | TryAsk
                | TryReadFile
                | TryWriteFile
                | TryAppendFile
                | TryReadLines
                | TryWriteLines
        ) {
            let outcome = if io {
                self.eval_io_builtin(plain, node, scope)
            } else {
                self.eval_list_builtin(plain, node, scope)
            };
            let gives_option = matches!(function, TryToI32 | TryToF32 | TryAsk);

            return match outcome {
                Ok(Value::Unit) => Ok(Value::Result(Ok(Box::new(Value::Bool(true))))),
                Ok(value) if gives_option => Ok(Value::Option(Some(Box::new(value)))),
                Ok(value) => Ok(Value::Result(Ok(Box::new(value)))),
                Err(problem) if is_recoverable(&problem.kind) => {
                    if gives_option {
                        Ok(Value::Option(None))
                    } else {
                        Ok(Value::Result(Err(problem.kind.to_string())))
                    }
                }
                Err(problem) => Err(problem),
            };
        }

        if function == Pop {
            let (name, indices) = self.eval_place(&node.arguments[0], scope)?;
            let popped = modify_list(scope, &name, &indices, span, |items| items.pop())?;

            return Ok(Value::Option(popped.map(Box::new)));
        }

        if matches!(function, ForEach | Any | All | FlatMap) {
            let Value::Array(items) = self.eval(&node.arguments[0], scope)? else {
                return Err(internal("a list was expected", span));
            };
            let apply = self.eval(&node.arguments[1], scope)?;
            let mut joined: Vec<Value> = Vec::new();

            for item in items.iter() {
                let outcome = self.call_value(&apply, vec![item.clone()], scope, span)?;

                match function {
                    // `any` stops at the first true, `all` at the first false.
                    Any if outcome == Value::Bool(true) => return Ok(Value::Bool(true)),
                    All if outcome == Value::Bool(false) => return Ok(Value::Bool(false)),
                    FlatMap => {
                        let Value::Array(part) = outcome else {
                            return Err(internal("`flat_map` needs lists", span));
                        };

                        if joined.len() + part.len() > MAX_LIST_ELEMENTS {
                            return Err(error(
                                RuntimeErrorKind::ListTooLong {
                                    limit: MAX_LIST_ELEMENTS,
                                },
                                span,
                            ));
                        }

                        joined.extend(part.iter().cloned());
                    }
                    _ => {}
                }
            }

            return Ok(match function {
                ForEach => Value::Unit,
                Any => Value::Bool(false),
                All => Value::Bool(true),
                _ => Value::Array(Rc::new(joined)),
            });
        }

        if matches!(function, Zip | Enumerate | Take | Drop) {
            let Value::Array(items) = self.eval(&node.arguments[0], scope)? else {
                return Err(internal("a list was expected", span));
            };

            let result = match function {
                Zip => {
                    let Value::Array(others) = self.eval(&node.arguments[1], scope)? else {
                        return Err(internal("a list was expected", span));
                    };

                    if items.len() != others.len() {
                        return Err(error(
                            RuntimeErrorKind::LengthMismatch {
                                function: "zip",
                                first: items.len(),
                                second: others.len(),
                            },
                            span,
                        ));
                    }

                    items
                        .iter()
                        .zip(others.iter())
                        .map(|(a, b)| Value::Tuple(Rc::new(vec![a.clone(), b.clone()])))
                        .collect()
                }
                Enumerate => items
                    .iter()
                    .enumerate()
                    .map(|(position, item)| {
                        Value::Tuple(Rc::new(vec![Value::I32(position as i32), item.clone()]))
                    })
                    .collect(),
                _ => {
                    let Value::I32(count) = self.eval(&node.arguments[1], scope)? else {
                        return Err(internal("a count is not an integer", span));
                    };
                    let name = if function == Take { "take" } else { "drop" };
                    let Ok(count) = usize::try_from(count) else {
                        return Err(error(
                            RuntimeErrorKind::NegativeCount {
                                function: name,
                                count,
                            },
                            span,
                        ));
                    };
                    let count = count.min(items.len());

                    if function == Take {
                        items[..count].to_vec()
                    } else {
                        items[count..].to_vec()
                    }
                }
            };

            return Ok(Value::Array(Rc::new(result)));
        }

        if function == ZipWith {
            let (Value::Array(first), Value::Array(second)) = (
                self.eval(&node.arguments[0], scope)?,
                self.eval(&node.arguments[1], scope)?,
            ) else {
                return Err(internal("lists were expected", span));
            };
            let combine = self.eval(&node.arguments[2], scope)?;

            if first.len() != second.len() {
                return Err(error(
                    RuntimeErrorKind::LengthMismatch {
                        function: "zip_with",
                        first: first.len(),
                        second: second.len(),
                    },
                    span,
                ));
            }

            let mut results = Vec::with_capacity(first.len());

            for (a, b) in first.iter().zip(second.iter()) {
                results.push(self.call_value(&combine, vec![a.clone(), b.clone()], scope, span)?);
            }

            return Ok(Value::Array(Rc::new(results)));
        }

        if matches!(function, Map | Filter | MinBy | MaxBy | Reduce) {
            let Value::Array(items) = self.eval(&node.arguments[0], scope)? else {
                return Err(internal("a list was expected", span));
            };

            if function == Reduce {
                let mut total = self.eval(&node.arguments[1], scope)?;
                let combine = self.eval(&node.arguments[2], scope)?;

                for item in items.iter() {
                    total = self.call_value(&combine, vec![total, item.clone()], scope, span)?;
                }

                return Ok(total);
            }

            let apply = self.eval(&node.arguments[1], scope)?;
            let mut results = Vec::new();
            let mut best: Option<(Value, &Value)> = None;

            for item in items.iter() {
                let outcome = self.call_value(&apply, vec![item.clone()], scope, span)?;

                match function {
                    Map => results.push(outcome),
                    Filter => {
                        if outcome == Value::Bool(true) {
                            results.push(item.clone());
                        }
                    }
                    _ => {
                        // A NaN key never wins; the first of equal keys does.
                        if matches!(&outcome, Value::F32(key) if key.is_nan()) {
                            continue;
                        }

                        let better = match &best {
                            None => true,
                            Some((current, _)) => {
                                let order = compare_keys(&outcome, current);

                                (function == MaxBy && order.is_gt())
                                    || (function == MinBy && order.is_lt())
                            }
                        };

                        if better {
                            best = Some((outcome, item));
                        }
                    }
                }
            }

            return Ok(match function {
                Map | Filter => Value::Array(Rc::new(results)),
                _ => Value::Option(
                    best.map(|(_, item)| item)
                        .or(items.first())
                        .map(|item| Box::new(item.clone())),
                ),
            });
        }

        if matches!(function, SortBy | SortWith) {
            let (name, indices) = self.eval_place(&node.arguments[0], scope)?;
            let ordering = self.eval(&node.arguments[1], scope)?;

            // Sort a copy: the ordering function runs user code, and must not run while the variable is borrowed.
            let current = modify_list(scope, &name, &indices, span, |items| items.clone())?;
            let sorted =
                self.sort_by_function(current, function == SortBy, &ordering, scope, span)?;

            modify_list(scope, &name, &indices, span, |items| *items = sorted)?;

            return Ok(Value::Unit);
        }

        if matches!(function, SortedBy | SortedWith) {
            let Value::Array(items) = self.eval(&node.arguments[0], scope)? else {
                return Err(internal("a list was expected", span));
            };
            let ordering = self.eval(&node.arguments[1], scope)?;
            let sorted = self.sort_by_function(
                items.to_vec(),
                function == SortedBy,
                &ordering,
                scope,
                span,
            )?;

            return Ok(Value::Array(Rc::new(sorted)));
        }

        if matches!(function, Sort | Reverse) {
            let (name, indices) = self.eval_place(&node.arguments[0], scope)?;

            modify_list(scope, &name, &indices, span, |items| {
                if function == Sort {
                    sort_values(items);
                } else {
                    items.reverse();
                }
            })?;

            return Ok(Value::Unit);
        }

        if function == Extend {
            let (name, indices) = self.eval_place(&node.arguments[0], scope)?;
            let Value::Array(more) = self.eval(&node.arguments[1], scope)? else {
                return Err(internal("`extend` needs a list", span));
            };

            return modify_list(scope, &name, &indices, span, |items| {
                if items.len() + more.len() > MAX_LIST_ELEMENTS {
                    return Err(RuntimeErrorKind::ListTooLong {
                        limit: MAX_LIST_ELEMENTS,
                    });
                }

                items.extend(more.iter().cloned());

                Ok(())
            })?
            .map(|()| Value::Unit)
            .map_err(|kind| error(kind, span));
        }

        if matches!(function, RemoveAt | TryRemoveAt | InsertAt) {
            let (name, indices) = self.eval_place(&node.arguments[0], scope)?;
            let Value::I32(index) = self.eval(&node.arguments[1], scope)? else {
                return Err(internal("an index is not an integer", span));
            };

            if function == InsertAt {
                let value = self.eval(&node.arguments[2], scope)?;

                modify_list(scope, &name, &indices, span, |items| {
                    let length = items.len();

                    match usize::try_from(index).ok().filter(|&at| at <= length) {
                        None => Err(RuntimeErrorKind::IndexOutOfBounds { index, length }),
                        Some(_) if length >= MAX_LIST_ELEMENTS => {
                            Err(RuntimeErrorKind::ListTooLong {
                                limit: MAX_LIST_ELEMENTS,
                            })
                        }
                        Some(at) => {
                            items.insert(at, value);

                            Ok(())
                        }
                    }
                })?
                .map_err(|kind| error(kind, span))?;

                return Ok(Value::Unit);
            }

            let removed = modify_list(scope, &name, &indices, span, |items| {
                let length = items.len();

                match usize::try_from(index).ok().filter(|&at| at < length) {
                    Some(at) => Ok(items.remove(at)),
                    None => Err(RuntimeErrorKind::IndexOutOfBounds { index, length }),
                }
            })?;

            return match (function, removed) {
                (RemoveAt, Ok(value)) => Ok(value),
                (RemoveAt, Err(kind)) => Err(error(kind, span)),
                (_, Ok(value)) => Ok(Value::Option(Some(Box::new(value)))),
                (_, Err(_)) => Ok(Value::Option(None)),
            };
        }

        let mut arguments = Vec::with_capacity(node.arguments.len());

        for argument in &node.arguments {
            arguments.push(self.eval(argument, scope)?);
        }

        let failed = |message: String| error(RuntimeErrorKind::UnwrapFailed { message }, span);

        match (function, arguments.as_slice()) {
            (Present, [value]) => Ok(Value::Option(Some(Box::new(value.clone())))),
            (Absent, []) => Ok(Value::Option(None)),
            (Success, [value]) => Ok(Value::Result(Ok(Box::new(value.clone())))),
            (Failure, [Value::String(message)]) => Ok(Value::Result(Err(message.clone()))),
            (IsSome, [Value::Option(inner)]) => Ok(Value::Bool(inner.is_some())),
            (IsNone, [Value::Option(inner)]) => Ok(Value::Bool(inner.is_none())),
            (IsOk, [Value::Result(inner)]) => Ok(Value::Bool(inner.is_ok())),
            (IsFail, [Value::Result(inner)]) => Ok(Value::Bool(inner.is_err())),
            (Unwrap, [Value::Option(inner)]) => match inner {
                Some(value) => Ok((**value).clone()),
                None => Err(failed("the Option is `none`".to_string())),
            },
            (Unwrap, [Value::Result(inner)]) => match inner {
                Ok(value) => Ok((**value).clone()),
                Err(message) => Err(failed(message.clone())),
            },
            (UnwrapOr, [Value::Option(inner), default]) => Ok(match inner {
                Some(value) => (**value).clone(),
                None => default.clone(),
            }),
            (UnwrapOr, [Value::Result(inner), default]) => Ok(match inner {
                Ok(value) => (**value).clone(),
                Err(_) => default.clone(),
            }),
            (ErrorOf, [Value::Result(inner)]) => match inner {
                Err(message) => Ok(Value::String(message.clone())),
                Ok(_) => Err(failed("`error_of` was given an `ok` Result".to_string())),
            },
            (Min, [Value::Array(items)]) => Ok(Value::Option(extreme(items, false).map(Box::new))),
            (Max, [Value::Array(items)]) => Ok(Value::Option(extreme(items, true).map(Box::new))),
            (Count, [Value::Array(items), wanted]) => Ok(Value::I32(
                i32::try_from(items.iter().filter(|item| *item == wanted).count())
                    .map_err(|_| error(RuntimeErrorKind::IntegerOverflow, span))?,
            )),
            (Count, [Value::String(text), Value::String(part)]) => {
                if part.is_empty() {
                    return Err(error(RuntimeErrorKind::EmptySearch, span));
                }

                Ok(Value::I32(
                    i32::try_from(text.matches(part.as_str()).count())
                        .map_err(|_| error(RuntimeErrorKind::IntegerOverflow, span))?,
                ))
            }
            (Unique, [Value::Array(items)]) => {
                let mut kept: Vec<Value> = Vec::new();

                for item in items.iter() {
                    if !kept.contains(item) {
                        kept.push(item.clone());
                    }
                }

                Ok(Value::Array(Rc::new(kept)))
            }
            (Sorted, [Value::Array(items)]) => {
                let mut copy = items.to_vec();

                sort_values(&mut copy);

                Ok(Value::Array(Rc::new(copy)))
            }
            (Reversed, [Value::Array(items)]) => {
                Ok(Value::Array(Rc::new(items.iter().rev().cloned().collect())))
            }
            (Contains, [Value::Array(items), wanted]) => Ok(Value::Bool(items.contains(wanted))),
            (Contains, [Value::String(text), Value::String(part)]) => {
                Ok(Value::Bool(text.contains(part.as_str())))
            }
            (IndexOf, [Value::Array(items), wanted]) => Ok(Value::Option(
                items
                    .iter()
                    .position(|item| item == wanted)
                    .and_then(|at| i32::try_from(at).ok())
                    .map(|at| Box::new(Value::I32(at))),
            )),
            (Slice, [Value::Array(items), Value::I32(start), Value::I32(end)]) => {
                let (from, to) =
                    slice_bounds(*start, *end, items.len()).map_err(|k| error(k, span))?;

                Ok(Value::Array(Rc::new(items[from..to].to_vec())))
            }
            (Slice, [Value::String(text), Value::I32(start), Value::I32(end)]) => {
                let length = text.chars().count();
                let (from, to) = slice_bounds(*start, *end, length).map_err(|k| error(k, span))?;

                checked_text(text.chars().skip(from).take(to - from).collect(), span)
            }
            (First, [Value::Array(items)]) => {
                Ok(Value::Option(items.first().cloned().map(Box::new)))
            }
            (Last, [Value::Array(items)]) => Ok(Value::Option(items.last().cloned().map(Box::new))),
            _ => Err(internal("invalid arguments for a built-in function", span)),
        }
    }

    // `append`, `split`, `join`, `lines`, `read_lines` and `write_lines`.
    fn eval_list_builtin<'a>(
        &mut self,
        builtin: BuiltinFunction,
        node: &'a FunctionCall,
        scope: &Rc<Scope<'a>>,
    ) -> Result<Value> {
        let span = node.span;

        if builtin == BuiltinFunction::Append {
            let [target, value] = &node.arguments[..] else {
                return Err(internal("`append` needs a list and a value", span));
            };
            let (name, indices) = self.eval_place(target, scope)?;
            let value = self.eval(value, scope)?;

            return match modify_list(scope, &name, &indices, span, |items| {
                if items.len() >= MAX_LIST_ELEMENTS {
                    return Err(());
                }

                items.push(value);

                Ok(())
            })? {
                Ok(()) => Ok(Value::Unit),
                Err(()) => Err(error(
                    RuntimeErrorKind::ListTooLong {
                        limit: MAX_LIST_ELEMENTS,
                    },
                    span,
                )),
            };
        }

        let mut arguments = Vec::with_capacity(node.arguments.len());

        for argument in &node.arguments {
            arguments.push(self.eval(argument, scope)?);
        }

        match (builtin, &arguments[..]) {
            (BuiltinFunction::Split, [Value::String(text), Value::String(separator)]) => {
                if separator.is_empty() {
                    return Err(error(RuntimeErrorKind::EmptySeparator, span));
                }

                string_list(text.split(separator.as_str()), span)
            }
            (BuiltinFunction::Lines, [Value::String(text)]) => string_list(text.lines(), span),
            (BuiltinFunction::ReadLines, [Value::String(path)]) => {
                let text = read_text_file(path, span)?;

                string_list(text.lines(), span)
            }
            (BuiltinFunction::Join, [Value::Array(items), Value::String(separator)]) => {
                let mut joined = String::new();

                for (position, item) in items.iter().enumerate() {
                    let Value::String(part) = item else {
                        return Err(internal("`join` needs a list of Strings", span));
                    };

                    if position > 0 {
                        joined.push_str(separator);
                    }

                    joined.push_str(part);

                    if joined.len() > MAX_STRING_BYTES {
                        break;
                    }
                }

                checked_text(joined, span)
            }
            (BuiltinFunction::WriteLines, [Value::String(path), Value::Array(items)]) => {
                let mut text = String::new();

                for item in items.iter() {
                    let Value::String(line) = item else {
                        return Err(internal("`write_lines` needs a list of Strings", span));
                    };

                    text.push_str(line);
                    text.push('\n');

                    if text.len() > MAX_STRING_BYTES {
                        break;
                    }
                }

                if text.len() > MAX_STRING_BYTES {
                    return Err(error(
                        RuntimeErrorKind::StringTooLong {
                            limit: MAX_STRING_BYTES,
                        },
                        span,
                    ));
                }

                std::fs::write(path, text).map_err(|problem| file_error(path, &problem, span))?;

                Ok(Value::Unit)
            }
            _ => Err(internal("invalid arguments for a built-in function", span)),
        }
    }

    // `ask`, `to_i32`, `to_f32` and the file functions. 
    // Every argument is a String.
    fn eval_io_builtin<'a>(
        &mut self,
        builtin: BuiltinFunction,
        node: &'a FunctionCall,
        scope: &Rc<Scope<'a>>,
    ) -> Result<Value> {
        let mut arguments = Vec::with_capacity(node.arguments.len());

        for argument in &node.arguments {
            match self.eval(argument, scope)? {
                Value::String(text) => arguments.push(text),
                _ => return Err(internal("this built-in needs Strings", node.span)),
            }
        }

        let span = node.span;
        let file_error = |path: &str, problem: &dyn std::fmt::Display| {
            error(
                RuntimeErrorKind::FileError {
                    path: path.to_string(),
                    message: problem.to_string(),
                },
                span,
            )
        };

        match (builtin, &arguments[..]) {
            (BuiltinFunction::Ask, [prompt]) => {
                self.output
                    .write_all(prompt.as_bytes())
                    .and_then(|()| self.output.flush())
                    .map_err(|problem| {
                        error(
                            RuntimeErrorKind::OutputFailed {
                                message: problem.to_string(),
                            },
                            span,
                        )
                    })?;

                let mut line = String::new();

                match self.input.read_line(&mut line) {
                    Ok(0) => Err(error(RuntimeErrorKind::EndOfInput, span)),
                    Ok(_) => {
                        if line.ends_with('\n') {
                            line.pop();

                            if line.ends_with('\r') {
                                line.pop();
                            }
                        }

                        checked_text(line, span)
                    }
                    Err(problem) => Err(error(
                        RuntimeErrorKind::InputFailed {
                            message: problem.to_string(),
                        },
                        span,
                    )),
                }
            }
            (BuiltinFunction::ToI32, [text]) => text
                .trim()
                .parse::<i32>()
                .map(Value::I32)
                .map_err(|_| invalid_number(text, "i32", span)),
            (BuiltinFunction::ToF32, [text]) => match text.trim().parse::<f32>() {
                Ok(number) if number.is_finite() => Ok(Value::F32(number)),
                _ => Err(invalid_number(text, "f32", span)),
            },
            (BuiltinFunction::ReadFile, [path]) => read_text_file(path, span).map(Value::String),
            (BuiltinFunction::WriteFile, [path, text]) => {
                std::fs::write(path, text).map_err(|problem| file_error(path, &problem))?;

                Ok(Value::Unit)
            }
            (BuiltinFunction::AppendFile, [path, text]) => {
                std::fs::OpenOptions::new()
                    .append(true)
                    .create(true)
                    .open(path)
                    .and_then(|mut file| file.write_all(text.as_bytes()))
                    .map_err(|problem| file_error(path, &problem))?;

                Ok(Value::Unit)
            }
            (BuiltinFunction::FileExists, [path]) => {
                Ok(Value::Bool(std::path::Path::new(path).exists()))
            }
            _ => Err(internal("invalid arguments for a built-in function", span)),
        }
    }

    // `length(xs)`
    fn eval_length<'a>(&mut self, node: &'a FunctionCall, scope: &Rc<Scope<'a>>) -> Result<Value> {
        let [argument] = &node.arguments[..] else {
            return Err(internal("`length` takes one argument", node.span));
        };

        match self.eval(argument, scope)? {
            Value::Array(items) => i32::try_from(items.len())
                .map(Value::I32)
                .map_err(|_| error(RuntimeErrorKind::IntegerOverflow, node.span)),
            // The number of characters, not bytes, so "é" has length 1.
            Value::String(text) => i32::try_from(text.chars().count())
                .map(Value::I32)
                .map_err(|_| error(RuntimeErrorKind::IntegerOverflow, node.span)),
            _ => Err(internal("`length` needs an array or a String", node.span)),
        }
    }

    // `text(x)`: what `show` would print, as a String.
    fn eval_text<'a>(&mut self, node: &'a FunctionCall, scope: &Rc<Scope<'a>>) -> Result<Value> {
        let [argument] = &node.arguments[..] else {
            return Err(internal("`text` takes one argument", node.span));
        };

        let value = self.eval(argument, scope)?;

        match value {
            Value::Range { .. } | Value::Unit => {
                Err(internal("this value has no text form", node.span))
            }
            other => checked_text(other.to_string(), node.span),
        }
    }
}

pub const MAX_STRING_BYTES: usize = 16 * 1024 * 1024; // The most bytes a String may have; this keeps a loop that doubles a string from using all the memory.

// Failures that a `try_...` function turns into `none` or `fail(...)`.
fn is_recoverable(kind: &RuntimeErrorKind) -> bool {
    matches!(
        kind,
        RuntimeErrorKind::FileError { .. }
            | RuntimeErrorKind::StringTooLong { .. }
            | RuntimeErrorKind::ListTooLong { .. }
            | RuntimeErrorKind::InvalidNumber { .. }
            | RuntimeErrorKind::EndOfInput
    )
}

pub const MAX_LIST_ELEMENTS: usize = 10_000_000; // The most elements one List may hold.

// A list of Strings, one for each piece.
fn string_list<'t>(pieces: impl Iterator<Item = &'t str>, span: Span) -> Result<Value> {
    let mut items = Vec::new();

    for piece in pieces {
        if items.len() >= MAX_LIST_ELEMENTS {
            return Err(error(
                RuntimeErrorKind::ListTooLong {
                    limit: MAX_LIST_ELEMENTS,
                },
                span,
            ));
        }

        items.push(Value::String(piece.to_string()));
    }

    Ok(Value::Array(Rc::new(items)))
}

fn file_error(path: &str, problem: &dyn std::fmt::Display, span: Span) -> RuntimeError {
    error(
        RuntimeErrorKind::FileError {
            path: path.to_string(),
            message: problem.to_string(),
        },
        span,
    )
}

// The whole file as text, at most `MAX_STRING_BYTES` long.
fn read_text_file(path: &str, span: Span) -> Result<String> {
    let file = std::fs::File::open(path).map_err(|problem| file_error(path, &problem, span))?;
    let mut bytes = Vec::new();

    // One byte more than the limit shows that the file is too big.
    file.take(MAX_STRING_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|problem| file_error(path, &problem, span))?;

    if bytes.len() > MAX_STRING_BYTES {
        return Err(error(
            RuntimeErrorKind::StringTooLong {
                limit: MAX_STRING_BYTES,
            },
            span,
        ));
    }

    String::from_utf8(bytes)
        .map_err(|_| file_error(path, &"the file is not valid UTF-8 text", span))
}

fn invalid_number(text: &str, expected: &'static str, span: Span) -> RuntimeError {
    // A long text is cut so the message stays on one line.
    let shown: String = text.trim().chars().take(40).collect();

    error(
        RuntimeErrorKind::InvalidNumber {
            text: shown,
            expected,
        },
        span,
    )
}

fn checked_text(text: String, span: Span) -> Result<Value> {
    if text.len() > MAX_STRING_BYTES {
        return Err(error(
            RuntimeErrorKind::StringTooLong {
                limit: MAX_STRING_BYTES,
            },
            span,
        ));
    }

    Ok(Value::String(text))
}

fn element_at(items: &[Value], index: i32) -> Option<Value> {
    usize::try_from(index)
        .ok()
        .and_then(|position| items.get(position))
        .cloned()
}

enum ElementError {
    OutOfBounds { index: i32, length: usize },
    WrongKind,
}

// One step from a variable into a part of its value.
#[derive(Debug, Clone)]
enum Step {
    Index(i32),
    Field(String),
}

// The part of `slot` that one step leads to. 
// Shared arrays, tuples and structs are copied first (`Rc::make_mut`), so the change cannot be seen through another variable.
fn step_into<'v>(
    slot: &'v mut Value,
    step: &Step,
) -> std::result::Result<&'v mut Value, ElementError> {
    match (slot, step) {
        (Value::Array(items), Step::Index(index)) => {
            let length = items.len();

            let Some(position) = usize::try_from(*index).ok().filter(|&p| p < length) else {
                return Err(ElementError::OutOfBounds {
                    index: *index,
                    length,
                });
            };

            Ok(&mut Rc::make_mut(items)[position])
        }
        (Value::Struct(value), Step::Field(name)) => Rc::make_mut(value)
            .fields
            .iter_mut()
            .find(|(field, _)| field == name)
            .map(|(_, field)| field)
            .ok_or(ElementError::WrongKind),
        (Value::Tuple(items), Step::Field(name)) => {
            let position: usize = name.parse().map_err(|_| ElementError::WrongKind)?;

            Rc::make_mut(items)
                .get_mut(position)
                .ok_or(ElementError::WrongKind)
        }
        _ => Err(ElementError::WrongKind),
    }
}

// Runs `change` on the list at `slot` followed by `steps`.
fn with_list<R>(
    slot: &mut Value,
    steps: &[Step],
    change: impl FnOnce(&mut Vec<Value>) -> R,
) -> std::result::Result<R, ElementError> {
    let mut current = slot;

    for step in steps {
        current = step_into(current, step)?;
    }

    let Value::Array(items) = current else {
        return Err(ElementError::WrongKind);
    };

    // Copies the list first if another variable still shares it.
    Ok(change(Rc::make_mut(items)))
}

// Changes the list that a place such as `xs`, `rows[0]` or `p.items` names, in place.
fn modify_list<R>(
    scope: &Rc<Scope<'_>>,
    name: &str,
    steps: &[Step],
    span: Span,
    change: impl FnOnce(&mut Vec<Value>) -> R,
) -> Result<R> {
    match scope.update(name, |slot| with_list(slot, steps, change)) {
        Some(Ok(result)) => Ok(result),
        Some(Err(ElementError::OutOfBounds { index, length })) => Err(error(
            RuntimeErrorKind::IndexOutOfBounds { index, length },
            span,
        )),
        Some(Err(ElementError::WrongKind)) => Err(internal("a list was expected", span)),
        None => Err(internal("a list in an unknown variable", span)),
    }
}

// `slice(x, start, end)` needs `0 <= start <= end <= length`.
fn slice_bounds(
    start: i32,
    end: i32,
    length: usize,
) -> std::result::Result<(usize, usize), RuntimeErrorKind> {
    let invalid = RuntimeErrorKind::InvalidSlice { start, end, length };

    let from = usize::try_from(start).map_err(|_| invalid.clone())?;
    let to = usize::try_from(end).map_err(|_| invalid.clone())?;

    if from > to || to > length {
        return Err(invalid);
    }

    Ok((from, to))
}

// Stores `value` at the part of `slot` that `steps` lead to.
fn set_element(
    slot: &mut Value,
    steps: &[Step],
    value: Value,
) -> std::result::Result<(), ElementError> {
    let mut current = slot;

    for step in steps {
        current = step_into(current, step)?;
    }

    *current = value;

    Ok(())
}

fn eval_literal(node: &LiteralExpression) -> Result<Value> {
    Ok(match &node.value {
        Literal::Integer(value) => Value::I32(
            i32::try_from(*value)
                .map_err(|_| error(RuntimeErrorKind::IntegerOverflow, node.span))?,
        ),
        Literal::Float(value) => Value::F32(*value as f32),
        Literal::Boolean(value) => Value::Bool(*value),
        Literal::String(value) => Value::String(value.clone()),
        Literal::Char(value) => Value::Char(*value),
    })
}

fn binary_operation(
    operator: BinaryOperator,
    left: Value,
    right: Value,
    span: Span,
) -> Result<Value> {
    use BinaryOperator::*;

    match operator {
        Add | Subtract | Multiply | Divide | Modulo => match (&left, &right) {
            (Value::I32(a), Value::I32(b)) => integer_operation(operator, *a, *b, span),
            (Value::String(a), Value::String(b)) if operator == Add => {
                let mut joined = String::with_capacity(a.len() + b.len());

                joined.push_str(a);
                joined.push_str(b);

                checked_text(joined, span)
            }
            // Everything else that reaches here is a tensor operation.
            _ => tensor_operation(operator, &left, &right, span),
        },
        Equal | NotEqual | Greater | Less | GreaterEqual | LessEqual => {
            // Arrays, Options and Results are compared by content, but only for equality.
            let same_kind = matches!(
                (&left, &right),
                (Value::Array(_), Value::Array(_))
                    | (Value::Option(_), Value::Option(_))
                    | (Value::Result(_), Value::Result(_))
                    | (Value::Tuple(_), Value::Tuple(_))
                    | (Value::Struct(_), Value::Struct(_))
            );

            if same_kind {
                return match operator {
                    Equal => Ok(Value::Bool(left == right)),
                    NotEqual => Ok(Value::Bool(left != right)),
                    _ => Err(internal("this type has no order", span)),
                };
            }

            let ordering = match (&left, &right) {
                (Value::I32(a), Value::I32(b)) => a.partial_cmp(b),
                (Value::F32(a), Value::F32(b)) => a.partial_cmp(b),
                (Value::Char(a), Value::Char(b)) => a.partial_cmp(b),
                (Value::Bool(a), Value::Bool(b)) => a.partial_cmp(b),
                (Value::String(a), Value::String(b)) => a.partial_cmp(b),
                _ => return Err(internal("invalid operands for a comparison", span)),
            };

            // `ordering` is None only when a float is NaN, which is never equal or ordered.
            Ok(Value::Bool(match operator {
                Equal => ordering == Some(Ordering::Equal),
                NotEqual => ordering != Some(Ordering::Equal),
                Greater => ordering == Some(Ordering::Greater),
                Less => ordering == Some(Ordering::Less),
                GreaterEqual => matches!(ordering, Some(Ordering::Greater | Ordering::Equal)),
                _ => matches!(ordering, Some(Ordering::Less | Ordering::Equal)),
            }))
        }
        MatrixMultiply => matrix_multiply(&left, &right, span),
        And | Or => Err(internal("logical operators are handled earlier", span)),
    }
}

fn float_operation(operator: BinaryOperator, a: f32, b: f32) -> f32 {
    match operator {
        BinaryOperator::Add => a + b,
        BinaryOperator::Subtract => a - b,
        BinaryOperator::Multiply => a * b,
        BinaryOperator::Divide => a / b,
        _ => a % b,
    }
}

// f32 arithmetic, applied elementwise when either side is a tensor. 
// A tensor and an f32 combine by using the f32 for every element. 
// Shapes were checked before the program ran, so a mismatch here is an interpreter bug.
fn tensor_operation(
    operator: BinaryOperator,
    left: &Value,
    right: &Value,
    span: Span,
) -> Result<Value> {
    let apply_all = |items: &[Value], other: &Value, tensor_first: bool| -> Result<Value> {
        let mut result = Vec::with_capacity(items.len());

        for item in items {
            result.push(if tensor_first {
                tensor_operation(operator, item, other, span)?
            } else {
                tensor_operation(operator, other, item, span)?
            });
        }

        Ok(Value::Array(Rc::new(result)))
    };

    match (left, right) {
        (Value::F32(a), Value::F32(b)) => Ok(Value::F32(float_operation(operator, *a, *b))),
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            let mut result = Vec::with_capacity(a.len());

            for (x, y) in a.iter().zip(b.iter()) {
                result.push(tensor_operation(operator, x, y, span)?);
            }

            Ok(Value::Array(Rc::new(result)))
        }
        (Value::Array(a), scalar @ Value::F32(_)) => apply_all(a, scalar, true),
        (scalar @ Value::F32(_), Value::Array(b)) => apply_all(b, scalar, false),
        _ => Err(internal(
            "invalid operands for an arithmetic operator",
            span,
        )),
    }
}

fn negate_tensor(value: &Value) -> Option<Value> {
    map_tensor(value, &|x| -x)
}

// Applies a function to an f32, or to every element of a tensor.
fn map_tensor(value: &Value, function: &dyn Fn(f32) -> f32) -> Option<Value> {
    match value {
        Value::F32(x) => Some(Value::F32(function(*x))),
        Value::Array(items) => items
            .iter()
            .map(|item| map_tensor(item, function))
            .collect::<Option<Vec<Value>>>()
            .map(|items| Value::Array(Rc::new(items))),
        _ => None,
    }
}

// A tensor of the given shape with every element equal to `fill`.
fn filled_tensor(shape: &[usize], fill: f32) -> Value {
    match shape.split_first() {
        None => Value::F32(fill),
        Some((first, rest)) => Value::Array(Rc::new(
            (0..*first).map(|_| filled_tensor(rest, fill)).collect(),
        )),
    }
}

// Adds every element, in row-major order, to the running total. 
// The fixed order makes the result the same on every run.
fn add_all(value: &Value, total: &mut f32) -> bool {
    match value {
        Value::F32(x) => {
            *total += *x;

            true
        }
        Value::Array(items) => items.iter().all(|item| add_all(item, total)),
        _ => false,
    }
}

// Swaps the rows and columns of a 2-D tensor.
fn transpose(value: &Value) -> Option<Value> {
    let rows = matrix_rows(value)?;
    let columns = rows.first()?.len();

    let result = (0..columns)
        .map(|j| Value::Array(Rc::new(rows.iter().map(|row| Value::F32(row[j])).collect())))
        .collect();

    Some(Value::Array(Rc::new(result)))
}

// The rows of a 2-D tensor as plain numbers.
fn matrix_rows(value: &Value) -> Option<Vec<Vec<f32>>> {
    let Value::Array(rows) = value else {
        return None;
    };

    rows.iter()
        .map(|row| match row {
            Value::Array(cells) => cells
                .iter()
                .map(|cell| match cell {
                    Value::F32(x) => Some(*x),
                    _ => None,
                })
                .collect(),
            _ => None,
        })
        .collect()
}

// `(m, k) @ (k, n)` gives `(m, n)`. 
// Each cell adds its products in order of the inner index, so the result is the same on every run.
fn matrix_multiply(left: &Value, right: &Value, span: Span) -> Result<Value> {
    let (Some(a), Some(b)) = (matrix_rows(left), matrix_rows(right)) else {
        return Err(internal("`@` needs two 2-dimensional tensors", span));
    };

    let inner = b.len();
    let columns = b.first().map_or(0, Vec::len);

    if a.iter().any(|row| row.len() != inner) {
        return Err(internal("matrix shapes do not agree", span));
    }

    let rows = a
        .iter()
        .map(|row| {
            let cells = (0..columns)
                .map(|j| {
                    let mut sum = 0.0_f32;

                    for (p, x) in row.iter().enumerate() {
                        sum += x * b[p][j];
                    }

                    Value::F32(sum)
                })
                .collect();

            Value::Array(Rc::new(cells))
        })
        .collect();

    Ok(Value::Array(Rc::new(rows)))
}

fn integer_operation(operator: BinaryOperator, a: i32, b: i32, span: Span) -> Result<Value> {
    let overflow = || error(RuntimeErrorKind::IntegerOverflow, span);

    let result = match operator {
        BinaryOperator::Add => a.checked_add(b).ok_or_else(overflow)?,
        BinaryOperator::Subtract => a.checked_sub(b).ok_or_else(overflow)?,
        BinaryOperator::Multiply => a.checked_mul(b).ok_or_else(overflow)?,
        BinaryOperator::Divide | BinaryOperator::Modulo => {
            if b == 0 {
                return Err(error(RuntimeErrorKind::DivisionByZero, span));
            }

            // Only i32::MIN divided by -1 is left to fail.
            if operator == BinaryOperator::Divide {
                a.checked_div(b).ok_or_else(overflow)?
            } else {
                a.checked_rem(b).ok_or_else(overflow)?
            }
        }
        _ => return Err(internal("not an arithmetic operator", span)),
    };

    Ok(Value::I32(result))
}

// Whether `value` fits the pattern. 
// The names the pattern binds are pushed on `bound`, from left to right.
fn bind_pattern(pattern: &Pattern, value: &Value, bound: &mut Vec<(String, Value)>) -> bool {
    match (&pattern.kind, value) {
        (PatternKind::Wildcard, _) => true,
        (PatternKind::Binding(name), _) => {
            bound.push((name.name.clone(), value.clone()));

            true
        }
        (PatternKind::None, Value::Option(None)) => true,
        (PatternKind::Some(inner), Value::Option(Some(item)))
        | (PatternKind::Ok(inner), Value::Result(Ok(item))) => bind_pattern(inner, item, bound),
        (PatternKind::Fail(inner), Value::Result(Err(message))) => {
            bind_pattern(inner, &Value::String(message.clone()), bound)
        }
        (PatternKind::Tuple(patterns), Value::Tuple(items)) => {
            patterns.len() == items.len()
                && patterns
                    .iter()
                    .zip(items.iter())
                    .all(|(pattern, item)| bind_pattern(pattern, item, bound))
        }
        (PatternKind::Struct { name, fields }, Value::Struct(item)) => {
            item.name == name.name
                && fields.iter().all(|field| {
                    item.fields
                        .iter()
                        .find(|(known, _)| *known == field.name.name)
                        .is_some_and(|(_, part)| bind_pattern(&field.pattern, part, bound))
                })
        }
        _ => false,
    }
}

// Sorts ascending and stably. The type checker only allows i32, f32, String and char;
// an f32 NaN goes last.
fn sort_values(items: &mut [Value]) {
    items.sort_by(compare_keys);
}

// Orders two values of the same sortable type (i32, f32, String or char).
fn compare_keys(a: &Value, b: &Value) -> std::cmp::Ordering {
    {
        match (a, b) {
            (Value::I32(x), Value::I32(y)) => x.cmp(y),
            (Value::F32(x), Value::F32(y)) => match x.partial_cmp(y) {
                Some(order) => order,
                // NaN is larger than every number, and equal to another NaN.
                None => x.is_nan().cmp(&y.is_nan()),
            },
            (Value::String(x), Value::String(y)) => x.cmp(y),
            (Value::Char(x), Value::Char(y)) => x.cmp(y),
            _ => std::cmp::Ordering::Equal,
        }
    }
}

// The smallest or largest item of a sortable list. 
// An f32 NaN is ignored unless every item is NaN.
fn extreme(items: &[Value], largest: bool) -> Option<Value> {
    let mut best: Option<&Value> = None;

    for item in items {
        if matches!(item, Value::F32(x) if x.is_nan()) {
            continue;
        }

        best = match best {
            None => Some(item),
            Some(current) => {
                let order = compare_keys(item, current);

                if (largest && order.is_gt()) || (!largest && order.is_lt()) {
                    Some(item)
                } else {
                    Some(current)
                }
            }
        };
    }

    best.or_else(|| items.first()).cloned()
}

// Every name an expression mentions, including the ones inside lambdas in it. 
// A lambda uses this to find the variables it has to copy.
fn collect_names(expression: &Expression, names: &mut Vec<String>) {
    match expression {
        Expression::Literal(_) => {}
        Expression::Identifier(node) => names.push(node.name.clone()),
        Expression::Unary(node) => collect_names(&node.operand, names),
        Expression::Binary(node) => {
            collect_names(&node.left, names);
            collect_names(&node.right, names);
        }
        Expression::Call(node) => {
            collect_names(&node.callee, names);

            for argument in &node.arguments {
                collect_names(argument, names);
            }
        }
        Expression::Index(node) => {
            collect_names(&node.target, names);
            collect_names(&node.index, names);
        }
        Expression::Grouping(node) => collect_names(&node.expression, names),
        Expression::Range(node) => {
            collect_names(&node.start, names);
            collect_names(&node.end, names);
        }
        Expression::Array(node) => {
            for element in &node.elements {
                collect_names(element, names);
            }
        }
        Expression::Interpolated(node) => {
            for part in &node.parts {
                if let StringPart::Expression(inner) = part {
                    collect_names(inner, names);
                }
            }
        }
        Expression::Tuple(node) => {
            for element in &node.elements {
                collect_names(element, names);
            }
        }
        Expression::Field(node) => collect_names(&node.target, names),
        Expression::Struct(node) => {
            for field in &node.fields {
                collect_names(&field.value, names);
            }
        }
        Expression::Lambda(node) => match &node.body {
            LambdaBody::Expression(body) => collect_names(body, names),
            LambdaBody::Block(block) => collect_block_names(&block.statements, names),
        },
    }
}

// The same for the statements of a lambda with a block body.
fn collect_block_names(statements: &[Statement], names: &mut Vec<String>) {
    for statement in statements {
        match statement {
            Statement::VariableDeclaration(node) => collect_names(&node.value, names),
            Statement::ConstantDeclaration(node) => collect_names(&node.value, names),
            Statement::Destructuring(node) => collect_names(&node.value, names),
            Statement::Assignment(node) => {
                for step in &node.path {
                    if let Accessor::Index(index) = step {
                        collect_names(index, names);
                    }
                }

                collect_names(&node.value, names);
            }
            Statement::Conditional(node) => {
                for branch in &node.branches {
                    collect_names(&branch.condition, names);
                    collect_block_names(&branch.body.statements, names);
                }

                if let Some(body) = &node.else_body {
                    collect_block_names(&body.statements, names);
                }
            }
            Statement::Match(node) => {
                collect_names(&node.scrutinee, names);

                for case in &node.cases {
                    collect_block_names(&case.body.statements, names);
                }
            }
            Statement::ForLoop(node) => {
                collect_names(&node.iterable, names);
                collect_block_names(&node.body.statements, names);
            }
            Statement::WhileLoop(node) => {
                collect_names(&node.condition, names);
                collect_block_names(&node.body.statements, names);
            }
            Statement::Return(node) => {
                if let Some(value) = &node.value {
                    collect_names(value, names);
                }
            }
            Statement::Show(node) => collect_names(&node.value, names),
            Statement::Expression(node) => collect_names(&node.expression, names),
            // A function defined inside cannot see variables from around it.
            Statement::FunctionDefinition(_)
            | Statement::StructDefinition(_)
            | Statement::Break(_)
            | Statement::Continue(_)
            | Statement::Import(_) => {}
        }
    }
}