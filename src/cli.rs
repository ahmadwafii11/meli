use std::fs;
use std::io::{BufRead, Write};

use crate::diagnostic::{render, Diagnostic};
use crate::driver::{compile, run_source_with_input, RunError};

pub const EXIT_OK: i32 = 0;
pub const EXIT_COMPILE_ERROR: i32 = 1;
pub const EXIT_RUNTIME_ERROR: i32 = 2;
pub const EXIT_USAGE: i32 = 64;

const USAGE: &str = "\
Usage: meli <command> <file.mlg>

Commands:
  check <file>   Check a program for errors without running it
  run <file>     Check a program and run it
  help           Show this message
  version        Show the version
";

// Runs the command line. 
// Returns the exit code.
pub fn run_cli(args: &[String], out: &mut (dyn Write + Send), err: &mut dyn Write) -> i32 {
    run_cli_with_input(args, &mut std::io::empty(), out, err)
}

// Like `run_cli`, with the lines `ask` reads coming from `input` (stdin in `meli`).
pub fn run_cli_with_input(
    args: &[String],
    input: &mut (dyn BufRead + Send),
    out: &mut (dyn Write + Send),
    err: &mut dyn Write,
) -> i32 {
    let command = args.first().map(String::as_str);

    match command {
        Some("check") | Some("run") => {
            let [_, path] = args else {
                let _ = writeln!(err, "error: `meli {}` needs exactly one file\n", args[0]);
                let _ = write!(err, "{USAGE}");
                return EXIT_USAGE;
            };

            run_file(command == Some("run"), path, input, out, err)
        }
        Some("help") | Some("--help") | Some("-h") => {
            let _ = write!(out, "{USAGE}");
            EXIT_OK
        }
        Some("version") | Some("--version") | Some("-V") => {
            let _ = writeln!(out, "meli {}", env!("CARGO_PKG_VERSION"));
            EXIT_OK
        }
        Some(other) => {
            let _ = writeln!(err, "error: unknown command `{other}`\n");
            let _ = write!(err, "{USAGE}");
            EXIT_USAGE
        }
        None => {
            let _ = write!(err, "{USAGE}");
            EXIT_USAGE
        }
    }
}

fn run_file(run: bool, path: &str, input: &mut (dyn BufRead + Send), out: &mut (dyn Write + Send), err: &mut dyn Write) -> i32 {
    let source = match fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            let _ = writeln!(err, "error: cannot read `{path}`: {error}");
            return EXIT_COMPILE_ERROR;
        }
    };

    if !run {
        return match compile(&source) {
            Ok(_) => {
                let _ = writeln!(out, "no errors found in {path}");
                EXIT_OK
            }
            Err(diagnostics) => report_compile_errors(path, &source, &diagnostics, err),
        };
    }

    match run_source_with_input(&source, input, out) {
        Ok(()) => EXIT_OK,
        Err(RunError::Compile(diagnostics)) => {
            report_compile_errors(path, &source, &diagnostics, err)
        }
        Err(RunError::Runtime(diagnostic)) => {
            // Make sure the program's own output comes before the error message.
            let _ = out.flush();
            let _ = write!(err, "{}", render(path, &source, &diagnostic));
            EXIT_RUNTIME_ERROR
        }
    }
}

fn report_compile_errors(
    path: &str,
    source: &str,
    diagnostics: &[Diagnostic],
    err: &mut dyn Write,
) -> i32 {
    for diagnostic in diagnostics {
        let _ = writeln!(err, "{}", render(path, source, diagnostic));
    }

    // A "note" (such as "too many errors") is not an error of its own.
    let count = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.label == "error")
        .count();
    let plural = if count == 1 { "" } else { "s" };

    let _ = writeln!(err, "found {count} error{plural} in {path}");

    EXIT_COMPILE_ERROR
}