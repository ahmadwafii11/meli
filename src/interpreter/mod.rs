mod error;
mod eval;
mod scope;
mod value;

pub use error::{RuntimeError, RuntimeErrorKind};
pub use value::Value;

use std::io::Write;

use crate::ast::Program;

pub const MAX_CALL_DEPTH: usize = 1000; // The deepest chain of nested function calls a program may make.

// The stack of the thread that runs a program. 
// It is far larger than the default so that MAX_CALL_DEPTH is reached before the real stack runs out.
const STACK_SIZE: usize = 256 * 1024 * 1024;

// Runs a checked program. 
// The text printed by `show` goes to `output`.
// Statements at the top level run in order, from top to bottom.
pub fn run(program: &Program, output: &mut (dyn Write + Send)) -> Result<(), RuntimeError> {
    std::thread::scope(|scope| {
        let handle = std::thread::Builder::new()
            .stack_size(STACK_SIZE)
            .spawn_scoped(scope, || eval::run_program(program, output))
            .expect("could not start the interpreter thread");

        match handle.join() {
            Ok(result) => result,
            Err(panic) => std::panic::resume_unwind(panic),
        }
    })
}