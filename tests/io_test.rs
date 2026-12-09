// Input (`ask`, `to_i32`, `to_f32`) and files (`read_file`, `write_file`, `append_file`,
// `file_exists`).

use std::io::Cursor;
use std::path::{Path, PathBuf};

use melilang::driver::{compile, run_source_with_input, RunError};
use melilang::semantic::Type;
use melilang::semantic::{check, SemanticErrorKind};

fn run_with(source: &str, input: &str) -> String {
    let mut output = Vec::new();

    if let Err(error) =
        run_source_with_input(source, &mut Cursor::new(input.to_string()), &mut output)
    {
        panic!("program failed: {error:?}\nsource: {source:?}");
    }

    String::from_utf8(output).unwrap()
}

// The message of the runtime error, and what was printed before it.
fn fails_with(source: &str, input: &str) -> (String, String) {
    let mut output = Vec::new();

    match run_source_with_input(source, &mut Cursor::new(input.to_string()), &mut output) {
        Err(RunError::Runtime(error)) => (error.message, String::from_utf8(output).unwrap()),
        other => panic!("expected a runtime error, got {other:?}"),
    }
}

fn type_errors(source: &str) -> Vec<SemanticErrorKind> {
    let program = melilang::parser::parse(source).unwrap();

    check(&program)
        .unwrap_err()
        .into_iter()
        .map(|error| error.kind)
        .collect()
}

// A folder of its own for each test, so files never clash.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("meli-io-test-{}-{name}", std::process::id()));

    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    dir
}

// A path as it is written inside a MeliLang string.
fn path_in(dir: &Path, file: &str) -> String {
    dir.join(file).to_string_lossy().replace('\\', "/")
}

// ----------------------------------------------------------
// ask
// ----------------------------------------------------------

#[test]
fn test_ask_reads_one_line_and_prints_the_prompt() {
    assert_eq!(
        run_with("let n be ask(\"Name? \")\nshow n\n", "Meli\n"),
        "Name? Meli\n"
    );
}

#[test]
fn test_ask_reads_lines_in_order() {
    let source = "show ask(\"\")\nshow ask(\"\")\nshow ask(\"\")\n";

    assert_eq!(run_with(source, "a\nb\nc\n"), "a\nb\nc\n");
}

#[test]
fn test_ask_strips_the_line_ending() {
    assert_eq!(run_with("show length(ask(\"\"))\n", "abc\r\n"), "3\n");
    assert_eq!(run_with("show length(ask(\"\"))\n", "abc\n"), "3\n");
    // The last line may have no line ending.
    assert_eq!(run_with("show length(ask(\"\"))\n", "abc"), "3\n");
    // Only one line ending is removed.
    assert_eq!(run_with("show length(ask(\"\"))\n", "abc\n\n"), "3\n");
}

#[test]
fn test_ask_gives_an_empty_string_for_an_empty_line() {
    assert_eq!(run_with("show length(ask(\"\"))\n", "\n"), "0\n");
}

#[test]
fn test_ask_keeps_spaces_and_unicode() {
    assert_eq!(run_with("show ask(\"\")\n", "  héllo  \n"), "  héllo  \n");
}

#[test]
fn test_ask_prompt_can_be_built_from_values() {
    let source = "let n be 2\nshow ask(f\"item {n}: \")\n";

    assert_eq!(run_with(source, "x\n"), "item 2: x\n");
}

#[test]
fn test_ask_without_input_is_an_error() {
    let (message, printed) = fails_with("show ask(\"q \")\n", "");

    assert_eq!(message, "`ask` found no more input to read");
    // The prompt was shown before the failure.
    assert_eq!(printed, "q ");

    let (message, _) = fails_with("show ask(\"\")\nshow ask(\"\")\n", "only one\n");

    assert!(message.contains("no more input"));
}

#[test]
fn test_ask_in_a_loop_and_a_function() {
    let source = "\
define function twice() returns String:
    let line be ask(\"\")
    return line + line

repeat for each i in 0..2:
    show twice()
";

    assert_eq!(run_with(source, "ab\ncd\n"), "abab\ncdcd\n");
}

#[test]
fn test_ask_is_a_string() {
    assert!(compile("let s: String be ask(\"\")\n").is_ok());
    assert_eq!(
        type_errors("let n: i32 be ask(\"\")\n"),
        vec![SemanticErrorKind::TypeMismatch {
            expected: Type::I32,
            found: Type::String
        }]
    );
}

#[test]
fn test_ask_needs_a_string_prompt() {
    assert!(matches!(
        type_errors("let a be ask(5)\n")[..],
        [SemanticErrorKind::ArgumentTypeMismatch { position: 1, .. }]
    ));
}

#[test]
fn test_ask_takes_exactly_one_argument() {
    assert!(compile("let a be ask()\n").is_err());
    assert!(compile("let a be ask(\"a\", \"b\")\n").is_err());
}

#[test]
fn test_a_program_can_hide_ask() {
    assert!(compile(
        "define function ask(x: i32) returns i32:\n    return x\nlet y: i32 be ask(1)\n"
    )
    .is_ok());
}

// ----------------------------------------------------------
// to_i32 and to_f32
// ----------------------------------------------------------

#[test]
fn test_to_i32() {
    assert_eq!(run_with("show to_i32(\"42\")\n", ""), "42\n");
    assert_eq!(run_with("show to_i32(\"-7\")\n", ""), "-7\n");
    assert_eq!(run_with("show to_i32(\"+7\")\n", ""), "7\n");
    assert_eq!(run_with("show to_i32(\"  12  \")\n", ""), "12\n");
    assert_eq!(
        run_with("show to_i32(\"2147483647\")\n", ""),
        "2147483647\n"
    );
    assert_eq!(
        run_with("show to_i32(\"-2147483648\")\n", ""),
        "-2147483648\n"
    );
}

#[test]
fn test_to_i32_rejects_what_is_not_a_whole_number() {
    for text in [
        "",
        " ",
        "abc",
        "1.5",
        "1e3",
        "2147483648",
        "-2147483649",
        "1 2",
        "0x10",
    ] {
        let (message, _) = fails_with(&format!("show to_i32(\"{text}\")\n"), "");

        assert!(
            message.starts_with("cannot read ") && message.ends_with("as i32"),
            "text: {text:?}, message: {message}"
        );
    }
}

#[test]
fn test_to_f32() {
    assert_eq!(run_with("show to_f32(\"1.5\")\n", ""), "1.5\n");
    assert_eq!(run_with("show to_f32(\"2\")\n", ""), "2.0\n");
    assert_eq!(run_with("show to_f32(\" -0.25 \")\n", ""), "-0.25\n");
    assert_eq!(run_with("show to_f32(\"1e2\")\n", ""), "100.0\n");
}

#[test]
fn test_to_f32_rejects_what_is_not_a_finite_number() {
    for text in ["", "abc", "nan", "inf", "-inf", "1e99", "1.2.3"] {
        let (message, _) = fails_with(&format!("show to_f32(\"{text}\")\n"), "");

        assert!(
            message.ends_with("as f32"),
            "text: {text:?}, message: {message}"
        );
    }
}

#[test]
fn test_numbers_typed_by_the_user() {
    let source = "\
let a be to_i32(ask(\"a: \"))
let b be to_i32(ask(\"b: \"))
show f\"{a} + {b} = {a + b}\"
";

    assert_eq!(run_with(source, "20\n22\n"), "a: b: 20 + 22 = 42\n");
}

#[test]
fn test_the_error_message_cuts_a_long_text() {
    let long = "x".repeat(200);
    let (message, _) = fails_with(&format!("show to_i32(\"{long}\")\n"), "");

    assert!(message.len() < 80, "message: {message}");
}

#[test]
fn test_to_number_types() {
    assert!(compile("let a: i32 be to_i32(\"1\")\nlet b: f32 be to_f32(\"1\")\n").is_ok());
    assert!(!type_errors("let a: f32 be to_i32(\"1\")\n").is_empty());
    assert!(matches!(
        type_errors("let a be to_i32(1)\n")[..],
        [SemanticErrorKind::ArgumentTypeMismatch { .. }]
    ));
}

// ----------------------------------------------------------
// files
// ----------------------------------------------------------

#[test]
fn test_write_then_read_a_file() {
    let dir = folder("write-read");
    let path = path_in(&dir, "a.txt");
    let source =
        format!("write_file(\"{path}\", \"hello\\nworld\\n\")\nshow read_file(\"{path}\")\n");

    assert_eq!(run_with(&source, ""), "hello\nworld\n\n");
    assert_eq!(
        std::fs::read_to_string(dir.join("a.txt")).unwrap(),
        "hello\nworld\n"
    );
}

#[test]
fn test_write_replaces_the_old_content() {
    let dir = folder("replace");
    let path = path_in(&dir, "a.txt");
    let source = format!(
        "write_file(\"{path}\", \"a long first text\")\nwrite_file(\"{path}\", \"short\")\nshow read_file(\"{path}\")\n"
    );

    assert_eq!(run_with(&source, ""), "short\n");
}

#[test]
fn test_append_adds_to_the_end_and_makes_the_file() {
    let dir = folder("append");
    let path = path_in(&dir, "log.txt");
    let source = format!(
        "append_file(\"{path}\", \"one\\n\")\nappend_file(\"{path}\", \"two\\n\")\nshow read_file(\"{path}\")\n"
    );

    assert_eq!(run_with(&source, ""), "one\ntwo\n\n");
}

#[test]
fn test_file_exists() {
    let dir = folder("exists");
    let path = path_in(&dir, "a.txt");
    let source = format!(
        "show file_exists(\"{path}\")\nwrite_file(\"{path}\", \"\")\nshow file_exists(\"{path}\")\n"
    );

    assert_eq!(run_with(&source, ""), "false\ntrue\n");
}

#[test]
fn test_file_exists_is_true_for_a_folder_too() {
    let dir = folder("exists-dir");
    let source = format!("show file_exists(\"{}\")\n", path_in(&dir, ""));

    assert_eq!(run_with(&source, ""), "true\n");
}

#[test]
fn test_an_empty_file_is_an_empty_string() {
    let dir = folder("empty");
    let path = path_in(&dir, "a.txt");
    let source = format!("write_file(\"{path}\", \"\")\nshow length(read_file(\"{path}\"))\n");

    assert_eq!(run_with(&source, ""), "0\n");
}

#[test]
fn test_unicode_survives_a_round_trip() {
    let dir = folder("unicode");
    let path = path_in(&dir, "a.txt");
    let source =
        format!("write_file(\"{path}\", \"héllo 🧡\")\nshow length(read_file(\"{path}\"))\n");

    assert_eq!(run_with(&source, ""), "7\n");
}

#[test]
fn test_reading_a_missing_file_is_an_error() {
    let dir = folder("missing");
    let path = path_in(&dir, "nothing.txt");
    let (message, _) = fails_with(&format!("show read_file(\"{path}\")\n"), "");

    assert!(
        message.starts_with(&format!("file `{path}`: ")),
        "message: {message}"
    );
}

#[test]
fn test_writing_into_a_missing_folder_is_an_error() {
    let dir = folder("no-folder");
    let path = path_in(&dir, "nope/a.txt");
    let (message, _) = fails_with(&format!("write_file(\"{path}\", \"x\")\n"), "");

    assert!(message.starts_with("file `"), "message: {message}");
}

#[test]
fn test_reading_a_file_that_is_not_text_is_an_error() {
    let dir = folder("binary");

    std::fs::write(dir.join("b.bin"), [0xff_u8, 0xfe, 0x00]).unwrap();

    let path = path_in(&dir, "b.bin");
    let (message, _) = fails_with(&format!("show read_file(\"{path}\")\n"), "");

    assert!(message.contains("not valid UTF-8"), "message: {message}");
}

#[test]
fn test_a_file_over_the_limit_is_refused() {
    let dir = folder("big");
    let file = std::fs::File::create(dir.join("big.txt")).unwrap();

    // A sparse file: the length is set without writing 16 MiB of data.
    file.set_len(16 * 1024 * 1024 + 1).unwrap();

    let path = path_in(&dir, "big.txt");
    let (message, _) = fails_with(&format!("show length(read_file(\"{path}\"))\n"), "");

    assert!(message.contains("longer than"), "message: {message}");
}

#[test]
fn test_a_file_of_exactly_the_limit_is_read() {
    let dir = folder("limit");
    let file = std::fs::File::create(dir.join("max.txt")).unwrap();

    // Zero bytes are valid (NUL) UTF-8 text.
    file.set_len(16 * 1024 * 1024).unwrap();

    let path = path_in(&dir, "max.txt");

    assert_eq!(
        run_with(&format!("show length(read_file(\"{path}\"))\n"), ""),
        "16777216\n"
    );
}

#[test]
fn test_file_function_types() {
    assert!(
        compile("let s: String be read_file(\"a\")\nlet b: bool be file_exists(\"a\")\n").is_ok()
    );
    assert!(compile("write_file(\"a\", \"b\")\nappend_file(\"a\", \"b\")\n").is_ok());
    // Writing returns nothing, so it is not a value.
    assert_eq!(
        type_errors("let x be write_file(\"a\", \"b\")\n"),
        vec![SemanticErrorKind::VoidValue]
    );
    assert_eq!(
        type_errors("show append_file(\"a\", \"b\")\n"),
        vec![SemanticErrorKind::VoidValue]
    );
}

#[test]
fn test_file_arguments_must_be_strings() {
    assert!(matches!(
        type_errors("write_file(\"a\", 5)\n")[..],
        [SemanticErrorKind::ArgumentTypeMismatch { position: 2, .. }]
    ));
    assert!(matches!(
        type_errors("let t be read_file(true)\n")[..],
        [SemanticErrorKind::ArgumentTypeMismatch { position: 1, .. }]
    ));
    assert!(matches!(
        type_errors("let t be file_exists('c')\n")[..],
        [SemanticErrorKind::ArgumentTypeMismatch { position: 1, .. }]
    ));
}

#[test]
fn test_file_functions_need_the_right_number_of_arguments() {
    assert!(compile("write_file(\"a\")\n").is_err());
    assert!(compile("let x be read_file()\n").is_err());
    assert!(compile("append_file(\"a\", \"b\", \"c\")\n").is_err());
}

#[test]
fn test_check_does_not_touch_files_or_input() {
    // Compiling only checks; nothing is read or written.
    let dir = folder("check-only");
    let path = path_in(&dir, "never.txt");

    assert!(compile(&format!("write_file(\"{path}\", ask(\"\"))\n")).is_ok());
    assert!(!dir.join("never.txt").exists());
}

#[test]
fn test_a_program_without_input_cannot_ask() {
    let mut output = Vec::new();
    let result = melilang::driver::run_source("show ask(\"\")\n", &mut output);

    assert!(matches!(result, Err(RunError::Runtime(_))));
}