use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

// These tests run the real `meli` program.

fn meli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_meli"))
        .args(args)
        .output()
        .expect("could not run meli")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn code(output: &Output) -> i32 {
    output.status.code().expect("meli was killed by a signal")
}

// Writes a program into a folder private to this test run and returns its path.
fn program(name: &str, source: &str) -> String {
    let dir: PathBuf = std::env::temp_dir().join(format!("meli-cli-test-{}", std::process::id()));

    fs::create_dir_all(&dir).unwrap();

    let path = dir.join(name);

    fs::write(&path, source).unwrap();

    path.to_string_lossy().into_owned()
}

fn example(name: &str) -> String {
    format!("{}/examples/{name}", env!("CARGO_MANIFEST_DIR"))
}

// ----------------------------------------------------------
// help, version, and usage errors
// ----------------------------------------------------------

#[test]
fn test_version() {
    for flag in ["version", "--version", "-V"] {
        let output = meli(&[flag]);

        assert_eq!(code(&output), 0);
        assert_eq!(
            stdout(&output),
            format!("meli {}\n", env!("CARGO_PKG_VERSION"))
        );
    }
}

#[test]
fn test_help() {
    for flag in ["help", "--help", "-h"] {
        let output = meli(&[flag]);

        assert_eq!(code(&output), 0);
        assert!(
            stdout(&output).contains("meli run <file>") || stdout(&output).contains("run <file>")
        );
        assert!(stderr(&output).is_empty());
    }
}

#[test]
fn test_no_arguments_is_a_usage_error() {
    let output = meli(&[]);

    assert_eq!(code(&output), 64);
    assert!(stderr(&output).contains("Usage: meli"));
    assert!(stdout(&output).is_empty());
}

#[test]
fn test_unknown_command() {
    let output = meli(&["build", "x.mlg"]);

    assert_eq!(code(&output), 64);
    assert!(stderr(&output).contains("unknown command `build`"));
}

#[test]
fn test_commands_need_exactly_one_file() {
    for args in [&["run"][..], &["check"], &["run", "a.mlg", "b.mlg"]] {
        let output = meli(args);

        assert_eq!(code(&output), 64, "args: {args:?}");
        assert!(
            stderr(&output).contains("needs exactly one file"),
            "args: {args:?}"
        );
    }
}

#[test]
fn test_missing_file() {
    let output = meli(&["run", "/no/such/file.mlg"]);

    assert_eq!(code(&output), 1);
    assert!(stderr(&output).contains("cannot read `/no/such/file.mlg`"));
}

// ----------------------------------------------------------
// check
// ----------------------------------------------------------

#[test]
fn test_check_a_valid_program() {
    let path = program("valid.mlg", "let x be 1\nshow x\n");
    let output = meli(&["check", &path]);

    assert_eq!(code(&output), 0);
    assert_eq!(stdout(&output), format!("no errors found in {path}\n"));
    assert!(stderr(&output).is_empty());
}

#[test]
fn test_check_does_not_run_the_program() {
    let path = program("quiet.mlg", "show \"should not print\"\n");
    let output = meli(&["check", &path]);

    assert_eq!(code(&output), 0);
    assert!(!stdout(&output).contains("should not print"));
}

#[test]
fn test_check_reports_a_type_error_with_the_source_line() {
    let path = program("type_error.mlg", "let x: f32 be 1\n");
    let output = meli(&["check", &path]);

    assert_eq!(code(&output), 1);
    assert_eq!(
        stderr(&output),
        format!(
            "\
error: expected f32, found i32 (there is no implicit conversion between i32 and f32)
 --> {path}:1:15
  |
1 | let x: f32 be 1
  |               ^

found 1 error in {path}
"
        )
    );
    assert!(stdout(&output).is_empty());
}

#[test]
fn test_check_reports_every_semantic_error() {
    let path = program("many.mlg", "show a\nshow b\nlet x be 1\nset x to 2\n");
    let output = meli(&["check", &path]);
    let text = stderr(&output);

    assert_eq!(code(&output), 1);
    assert!(text.contains("undefined name `a`"));
    assert!(text.contains("undefined name `b`"));
    assert!(text.contains("cannot assign to `x`"));
    assert!(
        text.ends_with(&format!("found 3 errors in {path}\n")),
        "{text}"
    );
}

#[test]
fn test_check_reports_a_syntax_error() {
    let path = program("syntax.mlg", "let x be\n");
    let output = meli(&["check", &path]);

    assert_eq!(code(&output), 1);
    assert!(stderr(&output).contains("error: expected an expression, found end of line"));
}

#[test]
fn test_check_reports_a_lexical_error() {
    let path = program("lexical.mlg", "let s be \"abc\n");
    let output = meli(&["check", &path]);

    assert_eq!(code(&output), 1);
    assert!(stderr(&output).contains("error: unterminated string literal"));
}

// ----------------------------------------------------------
// run
// ----------------------------------------------------------

#[test]
fn test_run_prints_the_program_output() {
    let path = program("run.mlg", "show 1 + 2\nshow \"done\"\n");
    let output = meli(&["run", &path]);

    assert_eq!(code(&output), 0);
    assert_eq!(stdout(&output), "3\ndone\n");
    assert!(stderr(&output).is_empty());
}

#[test]
fn test_run_refuses_a_program_with_errors() {
    let path = program("refused.mlg", "show 1\nshow missing\n");
    let output = meli(&["run", &path]);

    assert_eq!(code(&output), 1);
    assert!(stdout(&output).is_empty(), "nothing may run");
    assert!(stderr(&output).contains("undefined name `missing`"));
}

#[test]
fn test_run_runtime_error() {
    let path = program("runtime.mlg", "show 1\nlet z be 0\nshow 10 / z\nshow 2\n");
    let output = meli(&["run", &path]);

    assert_eq!(code(&output), 2);
    assert_eq!(stdout(&output), "1\n");
    assert_eq!(
        stderr(&output),
        format!(
            "\
runtime error: division by zero
 --> {path}:3:6
  |
3 | show 10 / z
  |      ^^^^^^
"
        )
    );
}

#[test]
fn test_run_infinite_recursion_exits_cleanly() {
    let path = program(
        "recursion.mlg",
        "define function f() returns i32:\n    return f()\nshow f()\n",
    );
    let output = meli(&["run", &path]);

    assert_eq!(code(&output), 2);
    assert!(stderr(&output).contains("too many nested function calls"));
}

#[test]
fn test_run_a_program_with_crlf_line_endings() {
    let path = program("crlf.mlg", "when true:\r\n    show 1\r\nshow 2\r\n");
    let output = meli(&["run", &path]);

    assert_eq!(code(&output), 0, "{}", stderr(&output));
    assert_eq!(stdout(&output), "1\n2\n");
}

#[test]
fn test_run_an_empty_file() {
    let path = program("empty.mlg", "");
    let output = meli(&["run", &path]);

    assert_eq!(code(&output), 0);
    assert!(stdout(&output).is_empty());
}

// ----------------------------------------------------------
// The example programs
// ----------------------------------------------------------

// Only checks that every example still works. What an example prints is up to
// whoever edits it, so the output is not compared.
#[test]
fn test_examples_pass_check_and_run() {
    for name in [
        "hello.mlg",
        "factorial.mlg",
        "fizzbuzz.mlg",
        "training.mlg",
        "arrays.mlg",
        "tensors.mlg",
        "ml_builtins.mlg",
        "strings.mlg",
        "lists.mlg",
        "options.mlg",
        "functions.mlg",
        "structs.mlg",
    ] {
        let path = example(name);

        let checked = meli(&["check", &path]);

        assert_eq!(code(&checked), 0, "check {name}:\n{}", stderr(&checked));

        let output = meli(&["run", &path]);

        assert_eq!(code(&output), 0, "run {name}:\n{}", stderr(&output));
        assert!(!stdout(&output).is_empty(), "{name} printed nothing");
    }
}

#[test]
fn test_check_reports_every_syntax_error_at_once() {
    let path = program(
        "many_syntax_errors.mlg",
        "let a be\nshow 1\nshow 2 +\nshow $\n",
    );
    let output = meli(&["check", &path]);
    let text = stderr(&output);

    assert_eq!(code(&output), 1);
    assert_eq!(text.matches("error:").count(), 3);
    assert!(text.ends_with(&format!("found 3 errors in {path}\n")));
}

#[test]
fn test_check_limits_the_errors_and_does_not_count_the_note() {
    let path = program("too_many_errors.mlg", &"show )\n".repeat(30));
    let output = meli(&["check", &path]);
    let text = stderr(&output);

    assert_eq!(code(&output), 1);
    assert_eq!(text.matches("error:").count(), 20);
    assert!(text.contains("note: too many errors; only the first 20 are shown"));
    assert!(text.ends_with(&format!("found 20 errors in {path}\n")));
}

// ----------------------------------------------------------
// input and files
// ----------------------------------------------------------

// Runs `meli run` with `input` on stdin, in `dir` when given.
fn meli_run_with_input(path: &str, input: &str, dir: Option<&PathBuf>) -> Output {
    use std::io::Write;
    use std::process::Stdio;

    let mut command = Command::new(env!("CARGO_BIN_EXE_meli"));

    command
        .args(["run", path])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if let Some(dir) = dir {
        command.current_dir(dir);
    }

    let mut child = command.spawn().expect("could not run meli");

    // The program may finish without reading everything; that is not an error here.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());

    child.wait_with_output().unwrap()
}

#[test]
fn test_run_reads_input_from_stdin() {
    let output = meli_run_with_input(&example("input.mlg"), "Meli\n20\n22\n1.5\n", None);

    assert_eq!(code(&output), 0, "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "What is your name? First whole number: Second whole number: A price: \
         Hello, Meli!\n20 + 22 = 42\nTwo of them cost 3.0\n"
    );
}

#[test]
fn test_run_with_no_input_stops_at_ask_with_exit_code_2() {
    let output = meli_run_with_input(&example("input.mlg"), "", None);
    let text = stderr(&output);

    assert_eq!(code(&output), 2);
    assert_eq!(stdout(&output), "What is your name? ");
    assert!(text.contains("runtime error: `ask` found no more input to read"));
    assert!(text.contains("ask(\"What is your name? \")"));
}

#[test]
fn test_run_reports_text_that_is_not_a_number() {
    let output = meli_run_with_input(&example("input.mlg"), "Meli\nabc\n", None);

    assert_eq!(code(&output), 2);
    assert!(stderr(&output).contains("cannot read \"abc\" as i32"));
}

#[test]
fn test_check_does_not_read_input() {
    let output = meli(&["check", &example("input.mlg")]);

    assert_eq!(code(&output), 0);
}

#[test]
fn test_the_files_example_writes_a_file_in_the_current_folder() {
    let dir = std::env::temp_dir().join(format!("meli-cli-files-{}", std::process::id()));

    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let output = meli_run_with_input(&example("files.mlg"), "", Some(&dir));

    assert_eq!(code(&output), 0, "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "meli_files_example.txt has 18 characters:\nline one\nline two\n\n"
    );
    assert_eq!(
        fs::read_to_string(dir.join("meli_files_example.txt")).unwrap(),
        "line one\nline two\n"
    );

    // Running again starts from a fresh file, not a longer one.
    let again = meli_run_with_input(&example("files.mlg"), "", Some(&dir));

    assert_eq!(stdout(&again), stdout(&output));
}

#[test]
fn test_a_missing_file_stops_the_program_with_exit_code_2() {
    let path = program("missing_file.mlg", "show read_file(\"no_such_file.txt\")\n");
    let output = meli(&["run", &path]);

    assert_eq!(code(&output), 2);
    assert!(stderr(&output).contains("file `no_such_file.txt`: "));
}

#[test]
fn test_the_options_example_reads_numbers_until_a_bad_line() {
    let output = meli_run_with_input(&example("options.mlg"), "10\n20\n\n", None);

    assert_eq!(code(&output), 0, "{}", stderr(&output));

    let text = stdout(&output);

    assert!(text.starts_with("some(4)\nnone\n-1\nrejected: an age cannot be negative\n"));
    assert!(text.contains("total: 30\n"));
    assert!(text.contains("could not read the file\n"));
    assert!(text.ends_with("Ahmad Wafi Fathurrahman is 23\ndone\n\nx\nv\nl\nd\nc\nb\na\n"));
}

#[test]
fn test_the_options_example_without_input_totals_zero() {
    let output = meli_run_with_input(&example("options.mlg"), "", None);

    assert_eq!(code(&output), 0, "{}", stderr(&output));
    assert!(stdout(&output).contains("total: 0\n"));
}

#[test]
fn test_unwrap_of_nothing_exits_with_code_2() {
    let path = program(
        "unwrap_none.mlg",
        "let a: Option[i32] be none()\nshow unwrap(a)\n",
    );
    let output = meli(&["run", &path]);

    assert_eq!(code(&output), 2);
    assert!(stderr(&output).contains("runtime error: `unwrap` failed: the Option is `none`"));
}