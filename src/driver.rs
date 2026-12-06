use std::io::Write;

use crate::diagnostic::Diagnostic;

use crate::interpreter;
use crate::ast::Program;
use crate::lexer::tokenize;
use crate::parser::parse_tokens;
use crate::semantic::check;

// Why a program did not finish.
#[derive(Debug, Clone, PartialEq)]
pub enum RunError {
    Compile(Vec<Diagnostic>), // Found before running: lexical, syntax, name, or type errors.
    Runtime(Diagnostic), // Found while running.
}

// Scans, parses, and checks a source text.
// The lexer and parser stop at their first error; the checker reports all of its errors.
pub fn compile(source: &str) -> Result<Program, Vec<Diagnostic>> {
    let tokens = tokenize(source).map_err(|error| vec![Diagnostic::from(error)])?;
    let program = parse_tokens(tokens).map_err(|error| vec![Diagnostic::from(error)])?;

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