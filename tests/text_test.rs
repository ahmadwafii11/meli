// Text: `String + String`, `text(x)`, `length("...")` and format strings `f"...{x}..."`.

mod common;

use common::{err_kind, tree};
use melilang::driver::{compile, run_source, RunError};
use melilang::interpreter::RuntimeErrorKind;
use melilang::lexer::{tokenize, LexerErrorKind, TokenKind};
use melilang::parser::{parse_recovering, ParseErrorKind};
use melilang::semantic::{check, SemanticErrorKind};

fn run(source: &str) -> String {
    let mut output = Vec::new();

    if let Err(error) = run_source(source, &mut output) {
        panic!("program failed: {error:?}\nsource: {source:?}");
    }

    String::from_utf8(output).unwrap()
}

fn type_errors(source: &str) -> Vec<SemanticErrorKind> {
    let program = melilang::parser::parse(source).unwrap();

    check(&program)
        .unwrap_err()
        .into_iter()
        .map(|error| error.kind)
        .collect()
}

// The first compile error as (line, column, message).
fn first_error(source: &str) -> (usize, usize, String) {
    let diagnostics = compile(source).unwrap_err();
    let first = &diagnostics[0];

    (
        first.span.start.line,
        first.span.start.column,
        first.message.clone(),
    )
}

// ----------------------------------------------------------
// Tokens
// ----------------------------------------------------------

#[test]
fn test_a_format_string_is_one_token() {
    let tokens = tokenize("f\"a {b} c\"\n").unwrap();

    assert_eq!(tokens[0].kind, TokenKind::FormatString);
    assert_eq!(tokens[0].lexeme, "f\"a {b} c\"");
}

#[test]
fn test_f_alone_is_still_an_identifier() {
    let kinds: Vec<TokenKind> = tokenize("f \"x\"\nfoo\"x\"\n")
        .unwrap()
        .iter()
        .map(|token| token.kind)
        .collect();

    assert_eq!(kinds[0], TokenKind::Identifier);
    assert_eq!(kinds[1], TokenKind::StringLiteral);
}

#[test]
fn test_plain_strings_may_hold_braces() {
    assert_eq!(run("show \"{x} and }\"\n"), "{x} and }\n");
}

#[test]
fn test_format_string_lexical_errors() {
    for (source, fragment) in [
        ("f\"a {} b\"\n", "needs an expression"),
        ("f\"a { } b\"\n", "needs an expression"),
        ("f\"a } b\"\n", "lone `}`"),
        ("f\"a {b {c}} d\"\n", "nested"),
        ("f\"a {\"b\"} d\"\n", "inside {...}"),
        ("f\"a {b # c} d\"\n", "comment"),
    ] {
        let error = tokenize(source).unwrap_err();

        assert!(
            matches!(error.kind, LexerErrorKind::InvalidInterpolation(_)),
            "source: {source:?}, error: {error:?}"
        );
        assert!(
            error.message().contains(fragment),
            "source: {source:?}, message: {}",
            error.message()
        );
    }
}

#[test]
fn test_format_string_unterminated_and_bad_escape() {
    assert_eq!(
        tokenize("f\"abc\n").unwrap_err().kind,
        LexerErrorKind::UnterminatedString
    );
    assert_eq!(
        tokenize("f\"abc {x}\n").unwrap_err().kind,
        LexerErrorKind::UnterminatedString
    );
    assert!(matches!(
        tokenize("f\"a\\qb\"\n").unwrap_err().kind,
        LexerErrorKind::InvalidEscapeSequence { .. }
    ));
}

// ----------------------------------------------------------
// Parsing
// ----------------------------------------------------------

#[test]
fn test_format_string_parts() {
    assert_eq!(
        tree("show f\"a {x} b {y + 1}\"\n"),
        "(show (interp \"a \" {x} \" b \" {(+ y 1)}))"
    );
    assert_eq!(tree("show f\"plain\"\n"), "(show (interp \"plain\"))");
    assert_eq!(tree("show f\"{x}\"\n"), "(show (interp {x}))");
    assert_eq!(tree("show f\"{x}{y}\"\n"), "(show (interp {x} {y}))");
    assert_eq!(tree("show f\"\"\n"), "(show (interp))");
}

#[test]
fn test_format_string_braces_and_escapes() {
    assert_eq!(
        tree("show f\"{{x}} {y}\"\n"),
        "(show (interp \"{x} \" {y}))"
    );
    assert_eq!(
        tree("show f\"a\\n\\t\\\"q\\\" {x}\"\n"),
        "(show (interp \"a\\n\\t\\\"q\\\" \" {x}))"
    );
}

#[test]
fn test_format_string_may_hold_any_expression() {
    assert_eq!(
        tree("show f\"{f(1, 2)}|{xs[0]}|{(a + b) * c}|{not done}\"\n"),
        "(show (interp {(call f 1 2)} \"|\" {(index xs 0)} \"|\" {(* (group (+ a b)) c)} \"|\" {(not done)}))"
    );
}

#[test]
fn test_blanks_inside_braces_are_ignored() {
    assert_eq!(tree("show f\"{  x  }\"\n"), "(show (interp {x}))");
}

#[test]
fn test_two_expressions_in_one_pair_of_braces() {
    assert!(matches!(
        err_kind("show f\"{a b}\"\n"),
        ParseErrorKind::InvalidInterpolation(_)
    ));
}

#[test]
fn test_a_broken_expression_points_into_the_string() {
    // The `+` has no right side; the error is on the closing brace, in the real file.
    assert_eq!(
        first_error("show f\"ab {1 +} cd\"\n"),
        (
            1,
            15,
            "expected an expression, found end of line".to_string()
        )
    );
    // A bad character inside braces is reported where it is.
    assert_eq!(first_error("show f\"é {1 $ 2}\"\n").1, 13);
    // On a later line, with indentation in front.
    let (line, column, _) = first_error("when true:\n    show f\"x {1 +}\"\n");

    assert_eq!((line, column), (2, 18));
}

#[test]
fn test_a_name_error_inside_braces_points_at_the_name() {
    let (line, column, message) = first_error("let a be 1\nshow f\"a={a} b={zz}\"\n");

    assert_eq!((line, column), (2, 17));
    assert!(message.contains("undefined name `zz`"));
}

#[test]
fn test_error_recovery_with_format_strings() {
    let (_, errors) = parse_recovering("show f\"{}\"\nshow 1 +\nshow f\"{a b}\"\nshow 2\n");

    assert_eq!(errors.len(), 3);
}

// ----------------------------------------------------------
// Types
// ----------------------------------------------------------

#[test]
fn test_string_plus_string_is_a_string() {
    assert!(compile("let s: String be \"a\" + \"b\" + \"c\"\n").is_ok());
}

#[test]
fn test_only_two_strings_can_be_joined() {
    for source in [
        "let s be \"n = \" + 5\n",
        "let s be 5 + \"n\"\n",
        "let s be \"a\" + 'b'\n",
        "let s be \"a\" - \"b\"\n",
        "let s be \"a\" * 2\n",
        "let s be true + \"a\"\n",
    ] {
        assert!(!type_errors(source).is_empty(), "source: {source:?}");
    }
}

#[test]
fn test_text_gives_a_string_from_any_value() {
    for value in ["1", "1.5", "true", "'c'", "\"s\"", "[1, 2]"] {
        assert!(
            compile(&format!("let s: String be text({value})\n")).is_ok(),
            "value: {value}"
        );
    }

    assert!(compile("let t: Tensor[f32, 2] be [1.0, 2.0]\nlet s: String be text(t)\n").is_ok());
}

#[test]
fn test_a_range_has_no_text_form() {
    assert!(matches!(
        type_errors("let s be text(0..3)\n")[..],
        [SemanticErrorKind::NotConvertibleToText { .. }]
    ));
}

#[test]
fn test_length_accepts_strings() {
    assert!(compile("let n: i32 be length(\"abc\")\n").is_ok());
    assert!(matches!(
        type_errors("let n be length(5)\n")[..],
        [SemanticErrorKind::ExpectedArray { .. }]
    ));
}

#[test]
fn test_a_format_string_is_a_string() {
    assert!(compile("let a be 1\nlet s: String be f\"{a} and {a + 1}\"\n").is_ok());
    assert_eq!(type_errors("let n: i32 be f\"x\"\n").len(), 1);
}

#[test]
fn test_types_inside_braces_are_checked() {
    assert!(!type_errors("let s be f\"{1 + 1.0}\"\n").is_empty());
    assert!(matches!(
        type_errors("let s be f\"{0..2}\"\n")[..],
        [SemanticErrorKind::NotConvertibleToText { .. }]
    ));
}

#[test]
fn test_a_function_without_a_result_cannot_be_embedded() {
    let source = "define function f():\n    show 1\nlet s be f\"{f()}\"\n";

    assert!(!type_errors(source).is_empty());
}

#[test]
fn test_strings_are_not_ordered() {
    assert!(!type_errors("let b be \"a\" is less than \"b\"\n").is_empty());
}

#[test]
fn test_text_can_be_hidden_by_the_program() {
    assert!(compile(
        "define function text(x: i32) returns i32:\n    return x\nlet y: i32 be text(1)\n"
    )
    .is_ok());
}

// ----------------------------------------------------------
// Running
// ----------------------------------------------------------

#[test]
fn test_join_strings() {
    assert_eq!(
        run("show \"Hello, \" + \"World\" + \"!\"\n"),
        "Hello, World!\n"
    );
    assert_eq!(run("show \"\" + \"\"\n"), "\n");
    assert_eq!(run("let a be \"x\"\nshow a + a + a\n"), "xxx\n");
}

#[test]
fn test_strings_are_values() {
    let source = "var a be \"ab\"\nlet b be a\nset a to a + \"c\"\nshow a\nshow b\n";

    assert_eq!(run(source), "abc\nab\n");
}

#[test]
fn test_text_of_each_type() {
    assert_eq!(run("show text(42)\n"), "42\n");
    assert_eq!(run("show text(-7)\n"), "-7\n");
    assert_eq!(run("show text(2.0)\n"), "2.0\n");
    assert_eq!(run("show text(0.5)\n"), "0.5\n");
    assert_eq!(run("show text(true)\n"), "true\n");
    assert_eq!(run("show text('x')\n"), "x\n");
    assert_eq!(run("show text(\"s\")\n"), "s\n");
    assert_eq!(run("show text([1, 2, 3])\n"), "[1, 2, 3]\n");
    assert_eq!(run("show text([\"a\", \"b\"])\n"), "[\"a\", \"b\"]\n");
    assert_eq!(run("show text(ones(2))\n"), "[1.0, 1.0]\n");
}

#[test]
fn test_text_is_a_string_you_can_join() {
    assert_eq!(run("show \"n = \" + text(5)\n"), "n = 5\n");
    assert_eq!(run("show text(1) + text(2)\n"), "12\n");
}

#[test]
fn test_length_counts_characters() {
    assert_eq!(run("show length(\"\")\n"), "0\n");
    assert_eq!(run("show length(\"abc\")\n"), "3\n");
    assert_eq!(run("show length(\"é🧡日\")\n"), "3\n");
    assert_eq!(run("show length(\"a\" + \"bc\")\n"), "3\n");
}

#[test]
fn test_format_string_output() {
    let source = "\
let name be \"Meli\"
let score be 41
show f\"Hello, {name}! Score: {score + 1}\"
";

    assert_eq!(run(source), "Hello, Meli! Score: 42\n");
}

#[test]
fn test_format_string_with_every_type() {
    let source = "show f\"{1}|{1.5}|{true}|{'c'}|{[1, 2]}|{ones(1)}\"\n";

    assert_eq!(run(source), "1|1.5|true|c|[1, 2]|[1.0]\n");
}

#[test]
fn test_format_string_braces_and_escapes_at_runtime() {
    assert_eq!(run("show f\"{{{1}}}\"\n"), "{1}\n");
    assert_eq!(run("show f\"a\\tb\\n{1}\"\n"), "a\tb\n1\n");
    assert_eq!(run("show f\"\\\\{1}\\\"\"\n"), "\\1\"\n");
}

#[test]
fn test_format_string_with_calls_and_indexing() {
    let source = "\
define function twice(x: i32) returns i32:
    return x * 2

let xs: Array[i32, 3] be [5, 6, 7]
show f\"{twice(4)} {xs[1]} {length(xs)} {twice(xs[2]) + 1}\"
";

    assert_eq!(run(source), "8 6 3 15\n");
}

#[test]
fn test_format_string_is_evaluated_each_time() {
    let source = "\
var n be 0
repeat for each i in 0..3:
    set n to n + i
    show f\"i={i} n={n}\"
";

    assert_eq!(run(source), "i=0 n=0\ni=1 n=1\ni=2 n=3\n");
}

#[test]
fn test_format_strings_nest_through_variables() {
    let source = "let inner be f\"{1 + 1}\"\nshow f\"[{inner}]\"\n";

    assert_eq!(run(source), "[2]\n");
}

#[test]
fn test_a_runtime_error_inside_braces_is_reported() {
    let program = compile("let z be 0\nshow f\"{1 / z}\"\n").unwrap();
    let mut output = Vec::new();
    let error = melilang::interpreter::run(&program, &mut output).unwrap_err();

    assert_eq!(error.kind, RuntimeErrorKind::DivisionByZero);
}

#[test]
fn test_the_loop_variable_in_a_message() {
    let source = "\
repeat for each i in 1..4:
    when i % 2 is equal to 0:
        continue
    show \"item \" + text(i)
";

    assert_eq!(run(source), "item 1\nitem 3\n");
}

#[test]
fn test_building_a_string_in_a_loop() {
    let source = "\
var line be \"\"
repeat for each i in 0..5:
    set line to line + text(i)
show line
";

    assert_eq!(run(source), "01234\n");
}

#[test]
fn test_a_string_that_grows_without_end_is_stopped() {
    let source = "var s be \"ab\"\nrepeat while true:\n    set s to s + s\n";
    let mut output = Vec::new();

    match run_source(source, &mut output) {
        Err(RunError::Runtime(error)) => {
            assert!(error.message.contains("would be longer than"), "{error:?}");
        }
        other => panic!("expected StringTooLong, got {other:?}"),
    }
}

#[test]
fn test_a_big_format_string_is_stopped_too() {
    let source = "var s be \"abcdefgh\"\nrepeat for each i in 0..40:\n    set s to f\"{s}{s}\"\n";
    let mut output = Vec::new();

    assert!(matches!(
        run_source(source, &mut output),
        Err(RunError::Runtime(error)) if error.message.contains("would be longer than")
    ));
}

#[test]
fn test_a_string_just_under_the_limit_works() {
    // 2^23 bytes doubled once more is exactly 16 MiB.
    let source = "\
var s be \"a\"
repeat for each i in 0..24:
    set s to s + s
show length(s)
";

    assert_eq!(run(source), "16777216\n");
}

#[test]
fn test_strings_compare_for_equality() {
    assert_eq!(run("show \"a\" + \"b\" is equal to \"ab\"\n"), "true\n");
    assert_eq!(run("show f\"{1}\" is equal to \"1\"\n"), "true\n");
}