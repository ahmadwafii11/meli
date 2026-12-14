#![allow(dead_code)]

use melilang::ast::*;
use melilang::parser::{parse, ParseError, ParseErrorKind};

// Prints an expression as an S-expression so tests can compare tree shape as text.
pub fn expr(e: &Expression) -> String {
    match e {
        Expression::Literal(l) => match &l.value {
            Literal::Integer(v) => v.to_string(),
            Literal::Float(v) => format!("{v:?}"),
            Literal::Boolean(v) => v.to_string(),
            Literal::String(v) => format!("{v:?}"),
            Literal::Char(v) => format!("{v:?}"),
        },
        Expression::Identifier(i) => i.name.clone(),
        Expression::Tuple(t) => {
            let elements: Vec<String> = t.elements.iter().map(expr).collect();

            format!("(tuple {})", elements.join(" "))
        }
        Expression::Field(f) => format!("(. {} {})", expr(&f.target), f.field.name),
        Expression::Struct(st) => {
            let fields: Vec<String> = st
                .fields
                .iter()
                .map(|f| format!("{}:{}", f.name.name, expr(&f.value)))
                .collect();

            format!("(new {} {})", st.name.name, fields.join(" "))
        }
        Expression::Unary(u) => {
            let op = match u.operator {
                UnaryOperator::Negate => "neg",
                UnaryOperator::Not => "not",
            };
            format!("({op} {})", expr(&u.operand))
        }
        Expression::Binary(b) => {
            let op = match b.operator {
                BinaryOperator::Add => "+",
                BinaryOperator::Subtract => "-",
                BinaryOperator::Multiply => "*",
                BinaryOperator::Divide => "/",
                BinaryOperator::Modulo => "%",
                BinaryOperator::MatrixMultiply => "@",
                BinaryOperator::Equal => "eq",
                BinaryOperator::NotEqual => "ne",
                BinaryOperator::Greater => "gt",
                BinaryOperator::Less => "lt",
                BinaryOperator::GreaterEqual => "ge",
                BinaryOperator::LessEqual => "le",
                BinaryOperator::And => "and",
                BinaryOperator::Or => "or",
            };
            format!("({op} {} {})", expr(&b.left), expr(&b.right))
        }
        Expression::Call(c) => {
            let mut s = format!("(call {}", expr(&c.callee));
            for a in &c.arguments {
                s.push(' ');
                s.push_str(&expr(a));
            }
            s.push(')');
            s
        }
        Expression::Index(i) => format!("(index {} {})", expr(&i.target), expr(&i.index)),
        Expression::Grouping(g) => format!("(group {})", expr(&g.expression)),
        Expression::Range(r) => format!("(range {} {})", expr(&r.start), expr(&r.end)),
        Expression::Lambda(l) => {
            let parameters: Vec<String> = l
                .parameters
                .iter()
                .map(|p| match &p.type_annotation {
                    Some(annotation) => format!("{}:{}", p.name.name, ty(annotation)),
                    None => p.name.name.clone(),
                })
                .collect();

            let name = match &l.name {
                Some(name) => format!(" {}", name.name),
                None => String::new(),
            };
            let returns = match &l.return_type {
                Some(annotation) => format!(" -> {}", ty(annotation)),
                None => String::new(),
            };
            let body = match &l.body {
                LambdaBody::Expression(body) => expr(body),
                LambdaBody::Block(body) => block(body),
            };

            format!("(lambda{name} ({}){returns} {body})", parameters.join(" "))
        }
        Expression::Interpolated(i) => {
            let mut s = String::from("(interp");
            for part in &i.parts {
                match part {
                    StringPart::Text(t) => s.push_str(&format!(" {t:?}")),
                    StringPart::Expression(e) => s.push_str(&format!(" {{{}}}", expr(e))),
                }
            }
            s.push(')');
            s
        }
        Expression::Array(a) => {
            let mut s = String::from("(array");
            for e in &a.elements {
                s.push(' ');
                s.push_str(&expr(e));
            }
            s.push(')');
            s
        }
    }
}

pub fn ty(t: &TypeExpression) -> String {
    match t {
        TypeExpression::Named(n) => n.name.clone(),
        TypeExpression::Tuple(t) => {
            let elements: Vec<String> = t.elements.iter().map(ty).collect();

            format!("({})", elements.join(", "))
        }
        TypeExpression::Function(f) => {
            let parameters: Vec<String> = f.parameters.iter().map(ty).collect();

            format!("Function[{} -> {}]", parameters.join(", "), ty(&f.result))
        }
        TypeExpression::Generic(g) => {
            let args: Vec<String> = g
                .arguments
                .iter()
                .map(|a| match a {
                    TypeArgument::Type(t) => ty(t),
                    TypeArgument::Integer(n) => n.to_string(),
                })
                .collect();
            format!("{}[{}]", g.name, args.join(", "))
        }
    }
}

fn block(b: &Block) -> String {
    let mut s = String::from("(block");
    for st in &b.statements {
        s.push(' ');
        s.push_str(&stmt(st));
    }
    s.push(')');
    s
}

pub fn stmt(s: &Statement) -> String {
    match s {
        Statement::VariableDeclaration(v) => {
            let kw = if v.mutable { "var" } else { "let" };
            match &v.type_annotation {
                Some(t) => format!("({kw} {}: {} {})", v.name.name, ty(t), expr(&v.value)),
                None => format!("({kw} {} {})", v.name.name, expr(&v.value)),
            }
        }
        Statement::ConstantDeclaration(c) => format!("(define {} {})", c.name.name, expr(&c.value)),
        Statement::Assignment(a) => {
            let path: String = a
                .path
                .iter()
                .map(|step| match step {
                    Accessor::Index(i) => format!("[{}]", expr(i)),
                    Accessor::Field(f) => format!(".{}", f.name),
                })
                .collect();
            format!("(set {}{} {})", a.target.name, path, expr(&a.value))
        }
        Statement::StructDefinition(d) => {
            let fields: Vec<String> = d
                .fields
                .iter()
                .map(|f| format!("{}:{}", f.name.name, ty(&f.type_annotation)))
                .collect();

            format!("(struct {} {})", d.name.name, fields.join(" "))
        }
        Statement::FunctionDefinition(f) => {
            let params: Vec<String> = f
                .parameters
                .iter()
                .map(|p| format!("{}: {}", p.name.name, ty(&p.type_annotation)))
                .collect();
            let ret = match &f.return_type {
                Some(t) => format!(" -> {}", ty(t)),
                None => String::new(),
            };
            format!(
                "(function {} ({}){} {})",
                f.name.name,
                params.join(" "),
                ret,
                block(&f.body)
            )
        }
        Statement::Conditional(c) => {
            let mut out = String::from("(if");
            for b in &c.branches {
                out.push_str(&format!(
                    " (when {} {})",
                    expr(&b.condition),
                    block(&b.body)
                ));
            }
            if let Some(e) = &c.else_body {
                out.push_str(&format!(" (otherwise {})", block(e)));
            }
            out.push(')');
            out
        }
        Statement::Match(m) => {
            let mut out = format!("(match {}", expr(&m.scrutinee));

            for case in &m.cases {
                let pattern = pattern_text(&case.pattern);

                out.push_str(&format!(" (case {} {})", pattern, block(&case.body)));
            }

            out.push(')');
            out
        }
        Statement::Destructuring(d) => format!(
            "({} {} {})",
            if d.mutable {
                "var-pattern"
            } else {
                "let-pattern"
            },
            pattern_text(&d.pattern),
            expr(&d.value)
        ),
        Statement::ForLoop(f) => format!(
            "(for {} {} {})",
            match &f.target {
                LoopTarget::Variable(name) => name.name.clone(),
                LoopTarget::Pattern(pattern) => pattern_text(pattern),
            },
            expr(&f.iterable),
            block(&f.body)
        ),
        Statement::WhileLoop(w) => format!("(while {} {})", expr(&w.condition), block(&w.body)),
        Statement::Return(r) => match &r.value {
            Some(v) => format!("(return {})", expr(v)),
            None => "(return)".to_string(),
        },
        Statement::Break(_) => "(break)".to_string(),
        Statement::Continue(_) => "(continue)".to_string(),
        Statement::Show(s) => format!("(show {})", expr(&s.value)),
        Statement::Import(i) => {
            let path: Vec<&str> = i.path.iter().map(|p| p.name.as_str()).collect();
            format!("(use {})", path.join("."))
        }
        Statement::Expression(e) => format!("(expr {})", expr(&e.expression)),
    }
}

// Parses a source text and prints each top-level statement, separated by a space.
pub fn tree(source: &str) -> String {
    let program = parse(source).unwrap_or_else(|e| panic!("parse failed for {source:?}: {e}"));
    program
        .statements
        .iter()
        .map(stmt)
        .collect::<Vec<_>>()
        .join(" ")
}

// Parses one expression written as a statement and prints it.
pub fn e(source: &str) -> String {
    let program = parse(source).unwrap_or_else(|e| panic!("parse failed for {source:?}: {e}"));
    assert_eq!(program.statements.len(), 1, "source: {source:?}");
    match &program.statements[0] {
        Statement::Expression(s) => expr(&s.expression),
        other => panic!("not an expression statement: {other:?}"),
    }
}

pub fn err(source: &str) -> ParseError {
    match parse(source) {
        Ok(p) => panic!("expected a parse error for {source:?}, got {p:?}"),
        Err(e) => e,
    }
}

pub fn err_kind(source: &str) -> ParseErrorKind {
    err(source).kind
}

// Prints a pattern the way it is written: `some((a, _))`, `Point(x: a)`.
pub fn pattern_text(pattern: &Pattern) -> String {
    match &pattern.kind {
        PatternKind::Wildcard => "_".to_string(),
        PatternKind::Binding(name) => name.name.clone(),
        PatternKind::None => "none".to_string(),
        PatternKind::Some(inner) => format!("some({})", pattern_text(inner)),
        PatternKind::Ok(inner) => format!("ok({})", pattern_text(inner)),
        PatternKind::Fail(inner) => format!("fail({})", pattern_text(inner)),
        PatternKind::Tuple(items) => {
            let items: Vec<String> = items.iter().map(pattern_text).collect();

            format!("({})", items.join(", "))
        }
        PatternKind::Struct { name, fields } => {
            let fields: Vec<String> = fields
                .iter()
                .map(|f| format!("{}: {}", f.name.name, pattern_text(&f.pattern)))
                .collect();

            format!("{}({})", name.name, fields.join(", "))
        }
    }
}