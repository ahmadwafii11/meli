use std::io::Write;

use crate::ast::Program;
use crate::diagnostic::Diagnostic;
use crate::interpreter;
use crate::parser::parse_recovering;
use crate::semantic::check;

// Why a program did not finish.
#[derive(Debug, Clone, PartialEq)]
pub enum RunError {
    // Found before running: lexical, syntax, name, or type errors.
    Compile(Vec<Diagnostic>),
    // Found while running.
    Runtime(Diagnostic),
}

// Scans, parses, and checks a source text.
// Lexical and syntax errors are all reported together (at most 20). Names and types
// are only checked when the syntax is correct, because a broken statement is missing.
pub fn compile(source: &str) -> Result<Program, Vec<Diagnostic>> {
    let (program, errors) = parse_recovering(source);

    if !errors.is_empty() {
        return Err(errors.into_iter().map(Diagnostic::from).collect());
    }

    check(&program).map_err(|errors| {
        errors
            .into_iter()
            .map(Diagnostic::from)
            .collect::<Vec<Diagnostic>>()
    })?;

    Ok(program)
}

// Compiles and runs a source text, writing the output of `show` to `output`.
pub fn run_source(source: &str, output: &mut (dyn Write + Send)) -> Result<(), RunError> {
    let program = compile(source).map_err(RunError::Compile)?;

    interpreter::run(&program, output).map_err(|error| {
        RunError::Runtime(Diagnostic::runtime_error(
            error.kind.to_string(),
            error.span,
        ))
    })
}