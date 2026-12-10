// `Option[T]`, `Result[T]`, the `try_...` functions, `first`, `last` and `pop`.

use std::io::Cursor;
use std::path::{Path, PathBuf};

use melilang::driver::{compile, run_source, run_source_with_input, RunError};
use melilang::parser::parse;
use melilang::semantic::{check, SemanticErrorKind, Type};

fn run(source: &str) -> String {
    let mut output = Vec::new();

    if let Err(error) = run_source(source, &mut output) {
        panic!("program failed: {error:?}\nsource: {source:?}");
    }

    String::from_utf8(output).unwrap()
}

fn run_with_input(source: &str, input: &str) -> String {
    let mut output = Vec::new();
    let mut input = Cursor::new(input.to_string());

    if let Err(error) = run_source_with_input(source, &mut input, &mut output) {
        panic!("program failed: {error:?}\nsource: {source:?}");
    }

    String::from_utf8(output).unwrap()
}

fn runtime_error(source: &str) -> String {
    let mut output = Vec::new();

    match run_source(source, &mut output) {
        Err(RunError::Runtime(error)) => error.message,
        other => panic!("expected a runtime error, got {other:?}"),
    }
}

fn type_errors(source: &str) -> Vec<SemanticErrorKind> {
    let program = parse(source).unwrap();

    check(&program)
        .unwrap_err()
        .into_iter()
        .map(|error| error.kind)
        .collect()
}

fn option_of(inner: Type) -> Type {
    Type::Option(Box::new(inner))
}

fn result_of(inner: Type) -> Type {
    Type::Result(Box::new(inner))
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("meli-option-test-{}-{name}", std::process::id()));

    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    dir
}

fn path_in(dir: &Path, file: &str) -> String {
    dir.join(file).to_string_lossy().replace('\\', "/")
}

// ----------------------------------------------------------
// Types
// ----------------------------------------------------------

#[test]
fn test_option_and_result_types_can_be_written() {
    assert!(compile("let a: Option[i32] be none()\n").is_ok());
    assert!(compile("let a: Result[String] be fail(\"x\")\n").is_ok());
    assert!(compile("let a: Option[List[i32]] be some([1])\n").is_ok());
    assert!(compile("let a: List[Option[i32]] be [some(1), none()]\n").is_ok());
    assert!(compile("let a: Option[Option[i32]] be some(none())\n").is_ok());
    assert!(compile("let a: Result[Option[i32]] be ok(some(1))\n").is_ok());
    assert!(compile("let a: Option[Array[i32, 2]] be some([1, 2])\n").is_ok());
}

#[test]
fn test_option_and_result_type_arguments() {
    for source in [
        "let a: Option be 1\n",
        "let a: Option[i32, i32] be 1\n",
        "let a: Option[3] be 1\n",
        "let a: Result[i32, String] be 1\n",
        "let a: Result[i32, 3] be 1\n",
    ] {
        assert!(
            type_errors(source).iter().any(|kind| matches!(
                kind,
                SemanticErrorKind::InvalidTypeArguments { .. }
                    | SemanticErrorKind::UnsupportedType { .. }
                    | SemanticErrorKind::UnknownType { .. }
            )),
            "source: {source:?}"
        );
    }
}

#[test]
fn test_some_and_ok_find_their_type() {
    assert!(compile("let a: Option[i32] be some(1)\nlet b: Result[f32] be ok(1.5)\n").is_ok());
    assert_eq!(
        type_errors("let a: Option[i32] be some(\"s\")\n"),
        vec![SemanticErrorKind::TypeMismatch {
            expected: Type::I32,
            found: Type::String
        }]
    );
    assert_eq!(
        type_errors("let a: Option[f32] be some(1)\n").len(),
        1,
        "no implicit conversion"
    );
    assert_eq!(
        type_errors("let a: Option[i32] be ok(1)\n"),
        vec![SemanticErrorKind::TypeMismatch {
            expected: option_of(Type::I32),
            found: result_of(Type::I32)
        }]
    );
}

#[test]
fn test_none_and_fail_need_a_known_type() {
    assert!(matches!(
        type_errors("let a be none()\n")[..],
        [SemanticErrorKind::NeedsKnownType {
            function: "none()",
            ..
        }]
    ));
    assert!(matches!(
        type_errors("let a be fail(\"x\")\n")[..],
        [SemanticErrorKind::NeedsKnownType {
            function: "fail(...)",
            ..
        }]
    ));
    assert!(matches!(
        type_errors("show none()\n")[..],
        [SemanticErrorKind::NeedsKnownType { .. }]
    ));
}

#[test]
fn test_none_takes_its_type_from_where_it_is_used() {
    let source = "\
define function pick(o: Option[i32]) returns Option[i32]:
    return o

define function nothing() returns Option[String]:
    return none()

var v: Option[i32] be some(1)
set v to none()
let w: Option[i32] be pick(none())
let x: Option[String] be nothing()
";

    assert!(compile(source).is_ok());
}

#[test]
fn test_fail_needs_a_string_message() {
    assert_eq!(
        type_errors("let a: Result[i32] be fail(5)\n"),
        vec![SemanticErrorKind::TypeMismatch {
            expected: Type::String,
            found: Type::I32
        }]
    );
    let kinds = type_errors("let a be fail(5)\n");

    assert_eq!(kinds.len(), 2);
    assert!(kinds
        .iter()
        .any(|kind| matches!(kind, SemanticErrorKind::NeedsKnownType { .. })));
    assert!(kinds
        .iter()
        .any(|kind| matches!(kind, SemanticErrorKind::ArgumentTypeMismatch { .. })));
}

#[test]
fn test_no_second_error_after_a_bad_type() {
    // The bad type is reported once; `none()` does not add another error.
    assert_eq!(type_errors("let a: Option[nonsense] be none()\n").len(), 1);
}

#[test]
fn test_option_and_result_are_different_types() {
    assert!(!type_errors("let a: Option[i32] be some(1)\nlet b: Result[i32] be a\n").is_empty());
    assert!(!type_errors("let a: Option[i32] be some(1)\nlet b: Option[f32] be a\n").is_empty());
    assert!(!type_errors("let a: Option[i32] be some(1)\nlet b: i32 be a\n").is_empty());
}

#[test]
fn test_is_functions() {
    assert!(compile(
        "let a: Option[i32] be some(1)\nlet b: bool be is_some(a)\nlet c: bool be is_none(a)\n"
    )
    .is_ok());
    assert!(compile(
        "let a: Result[i32] be ok(1)\nlet b: bool be is_ok(a)\nlet c: bool be is_fail(a)\n"
    )
    .is_ok());
    assert_eq!(
        type_errors("show is_some(1)\n"),
        vec![SemanticErrorKind::ExpectedKind {
            needs: "an Option",
            found: Type::I32
        }]
    );
    assert_eq!(
        type_errors("show is_ok(some(1))\n"),
        vec![SemanticErrorKind::ExpectedKind {
            needs: "a Result",
            found: option_of(Type::I32)
        }]
    );
}

#[test]
fn test_unwrap_types() {
    assert!(compile("let a: i32 be unwrap(some(1))\nlet b: String be unwrap(ok(\"x\"))\n").is_ok());
    assert_eq!(
        type_errors("show unwrap(5)\n"),
        vec![SemanticErrorKind::ExpectedKind {
            needs: "an Option or a Result",
            found: Type::I32
        }]
    );
    assert!(compile("let a: i32 be unwrap_or(some(1), 2)\n").is_ok());
    assert_eq!(
        type_errors("show unwrap_or(some(1), \"a\")\n"),
        vec![SemanticErrorKind::ArgumentTypeMismatch {
            function: "unwrap_or".to_string(),
            position: 2,
            expected: Type::I32,
            found: Type::String
        }]
    );
    // The default can be `[]` or `none()` where the inner type is known.
    assert!(
        compile("let a: Option[List[i32]] be none()\nlet b: List[i32] be unwrap_or(a, [])\n")
            .is_ok()
    );
}

#[test]
fn test_error_of_needs_a_result() {
    assert!(compile("let a: String be error_of(fail(\"x\") is equal to fail(\"y\"))\n").is_err());
    assert!(compile("let r: Result[i32] be ok(1)\nlet m: String be error_of(r)\n").is_ok());
    assert_eq!(
        type_errors("let o: Option[i32] be some(1)\nshow error_of(o)\n"),
        vec![SemanticErrorKind::ExpectedKind {
            needs: "a Result",
            found: option_of(Type::I32)
        }]
    );
}

#[test]
fn test_try_function_types() {
    let source = "\
let a: Option[i32] be try_to_i32(\"1\")
let b: Option[f32] be try_to_f32(\"1\")
let c: Option[String] be try_ask(\"\")
let d: Result[String] be try_read_file(\"x\")
let e: Result[List[String]] be try_read_lines(\"x\")
let f: Result[bool] be try_write_file(\"x\", \"y\")
let g: Result[bool] be try_append_file(\"x\", \"y\")
let h: Result[bool] be try_write_lines(\"x\", [\"y\"])
";

    assert!(compile(source).is_ok());
    assert!(!type_errors("let a: Option[f32] be try_to_i32(\"1\")\n").is_empty());
    assert!(matches!(
        type_errors("show try_to_i32(1)\n")[..],
        [SemanticErrorKind::ArgumentTypeMismatch { .. }]
    ));
    assert!(compile("show try_write_lines(\"x\", [])\n").is_ok());
}

#[test]
fn test_first_last_and_pop_types() {
    let source = "\
var xs: List[i32] be [1]
let a: Option[i32] be first(xs)
let b: Option[i32] be last(xs)
let c: Option[i32] be pop(xs)
";

    assert!(compile(source).is_ok());
    assert_eq!(
        type_errors("show first(5)\n"),
        vec![SemanticErrorKind::ExpectedKind {
            needs: "a List",
            found: Type::I32
        }]
    );
    assert!(!type_errors("let a: Array[i32, 1] be [1]\nshow first(a)\n").is_empty());
}

#[test]
fn test_pop_needs_a_var() {
    assert_eq!(
        type_errors("let xs: List[i32] be [1]\nshow pop(xs)\n"),
        vec![SemanticErrorKind::PopFromImmutable {
            name: "xs".to_string()
        }]
    );
    assert_eq!(
        type_errors("var xs: List[List[i32]] be [[1]]\nshow pop(xs[0])\n"),
        vec![SemanticErrorKind::PopTargetNotVariable]
    );
    assert_eq!(
        type_errors("define function f(xs: List[i32]):\n    show pop(xs)\n"),
        vec![SemanticErrorKind::PopFromImmutable {
            name: "xs".to_string()
        }]
    );
    assert_eq!(
        type_errors("show pop(nothing)\n"),
        vec![SemanticErrorKind::UndefinedName {
            name: "nothing".to_string()
        }]
    );
}

#[test]
fn test_pop_needs_a_list() {
    assert_eq!(
        type_errors("var s be 1\nshow pop(s)\n"),
        vec![SemanticErrorKind::ExpectedKind {
            needs: "a List",
            found: Type::I32
        }]
    );
}

#[test]
fn test_pop_can_be_a_statement() {
    assert!(compile("var xs: List[i32] be [1]\npop(xs)\n").is_ok());
}

#[test]
fn test_a_program_can_hide_the_new_names() {
    let source = "\
define function first(x: i32) returns i32:
    return x + 1

define function some(x: i32) returns i32:
    return x * 2

let a: i32 be first(1)
let b: i32 be some(4)
show a + b
";

    assert_eq!(run(source), "10\n");
}

#[test]
fn test_a_program_can_hide_pop_without_the_var_rule() {
    let source = "\
define function pop(x: i32) returns i32:
    return x

let n: i32 be 5
show pop(n)
";

    assert_eq!(run(source), "5\n");
}

#[test]
fn test_option_arity() {
    assert!(compile("let a: Option[i32] be none(1)\n").is_err());
    assert!(compile("let a: Option[i32] be some()\n").is_err());
    assert!(compile("show unwrap_or(some(1))\n").is_err());
    assert!(compile("show is_some()\n").is_err());
}

// ----------------------------------------------------------
// Running Option and Result
// ----------------------------------------------------------

#[test]
fn test_show_and_text() {
    let source = "\
let a: Option[i32] be some(5)
let b: Option[i32] be none()
let c: Result[i32] be ok(3)
let d: Result[i32] be fail(\"bad\")
show a
show b
show c
show d
show text(a) + text(b)
show f\"{c} {d}\"
";

    assert_eq!(
        run(source),
        "some(5)\nnone\nok(3)\nfail(\"bad\")\nsome(5)none\nok(3) fail(\"bad\")\n"
    );
}

#[test]
fn test_show_uses_the_element_format_inside() {
    assert_eq!(run("show some(\"x\")\n"), "some(\"x\")\n");
    assert_eq!(run("show some('c')\n"), "some('c')\n");
    assert_eq!(run("show some(2.0)\n"), "some(2.0)\n");
    assert_eq!(run("show some([1, 2])\n"), "some([1, 2])\n");
    assert_eq!(run("show ok(true)\n"), "ok(true)\n");
    assert_eq!(
        run("let a: Option[Option[i32]] be some(none())\nshow a\n"),
        "some(none)\n"
    );
    assert_eq!(
        run("let a: List[Option[i32]] be [some(1), none()]\nshow a\n"),
        "[some(1), none]\n"
    );
    assert_eq!(
        run("let a: Result[String] be fail(\"it \\\"broke\\\"\")\nshow a\n"),
        "fail(\"it \\\"broke\\\"\")\n"
    );
}

#[test]
fn test_is_functions_at_runtime() {
    let source = "\
let a: Option[i32] be some(1)
let b: Option[i32] be none()
let c: Result[i32] be ok(1)
let d: Result[i32] be fail(\"x\")
show is_some(a)
show is_some(b)
show is_none(a)
show is_none(b)
show is_ok(c)
show is_ok(d)
show is_fail(c)
show is_fail(d)
";

    assert_eq!(
        run(source),
        "true\nfalse\nfalse\ntrue\ntrue\nfalse\nfalse\ntrue\n"
    );
}

#[test]
fn test_unwrap() {
    assert_eq!(run("show unwrap(some(5))\n"), "5\n");
    assert_eq!(run("show unwrap(ok(\"x\"))\n"), "x\n");
    assert_eq!(run("show unwrap(some([1, 2]))\n"), "[1, 2]\n");
}

#[test]
fn test_unwrap_of_nothing_is_a_runtime_error() {
    let message = runtime_error("let a: Option[i32] be none()\nshow unwrap(a)\n");

    assert_eq!(message, "`unwrap` failed: the Option is `none`");
}

#[test]
fn test_unwrap_of_a_failure_shows_its_message() {
    let message = runtime_error("let r: Result[i32] be fail(\"disk full\")\nshow unwrap(r)\n");

    assert_eq!(message, "`unwrap` failed: disk full");
}

#[test]
fn test_unwrap_or() {
    assert_eq!(run("show unwrap_or(some(5), 0)\n"), "5\n");
    assert_eq!(
        run("let a: Option[i32] be none()\nshow unwrap_or(a, 7)\n"),
        "7\n"
    );
    assert_eq!(
        run("let r: Result[i32] be fail(\"x\")\nshow unwrap_or(r, 8)\n"),
        "8\n"
    );
    assert_eq!(
        run("let a: Option[List[i32]] be none()\nshow length(unwrap_or(a, []))\n"),
        "0\n"
    );
}

#[test]
fn test_error_of() {
    assert_eq!(
        run("let r: Result[i32] be fail(\"why\")\nshow error_of(r)\n"),
        "why\n"
    );
    assert!(runtime_error("show error_of(ok(1))\n").contains("`error_of` was given an `ok` Result"));
}

#[test]
fn test_equality() {
    let source = "\
let a: Option[i32] be some(5)
let n: Option[i32] be none()
show a is equal to some(5)
show a is equal to some(6)
show a is equal to n
show n is equal to none()
show a is not equal to none()
show none() is equal to n
let r: Result[i32] be ok(1)
show r is equal to ok(1)
show r is equal to fail(\"x\")
show fail(\"x\") is equal to fail(\"x\")
";

    assert!(
        compile(source).is_err(),
        "`fail(\"x\") is equal to fail(\"x\")` has no type"
    );

    let source = source.replace("show fail(\"x\") is equal to fail(\"x\")\n", "");

    assert_eq!(
        run(&source),
        "true\nfalse\nfalse\ntrue\ntrue\ntrue\ntrue\nfalse\n"
    );
}

#[test]
fn test_options_have_no_order() {
    assert!(!type_errors("show some(1) is less than some(2)\n").is_empty());
}

#[test]
fn test_options_cannot_be_indexed_or_looped() {
    assert!(!type_errors("let a: Option[i32] be some(1)\nshow a[0]\n").is_empty());
    assert!(
        !type_errors("let a: Option[i32] be some(1)\nrepeat for each x in a:\n    show x\n")
            .is_empty()
    );
}

#[test]
fn test_values_are_copied() {
    let source = "\
var a: Option[List[i32]] be some([1])
let b be a
set a to none()
show a
show b
";

    assert_eq!(run(source), "none\nsome([1])\n");
}

#[test]
fn test_functions_returning_options() {
    let source = "\
define function half(n: i32) returns Option[i32]:
    when n % 2 is equal to 0:
        return some(n / 2)
    return none()

define function check(n: i32) returns Result[i32]:
    when n is less than 0:
        return fail(\"negative\")
    return ok(n)

show half(4)
show half(3)
show check(5)
show check(-1)
show unwrap_or(half(5), -1)
";

    assert_eq!(
        run(source),
        "some(2)\nnone\nok(5)\nfail(\"negative\")\n-1\n"
    );
}

#[test]
fn test_using_is_some_before_unwrap() {
    let source = "\
let a: Option[i32] be some(3)
when is_some(a):
    show unwrap(a) + 1
otherwise:
    show \"nothing\"
";

    assert_eq!(run(source), "4\n");
}

// ----------------------------------------------------------
// The try_ functions
// ----------------------------------------------------------

#[test]
fn test_try_to_numbers() {
    assert_eq!(run("show try_to_i32(\"42\")\n"), "some(42)\n");
    assert_eq!(run("show try_to_i32(\" -7 \")\n"), "some(-7)\n");
    assert_eq!(run("show try_to_i32(\"abc\")\n"), "none\n");
    assert_eq!(run("show try_to_i32(\"\")\n"), "none\n");
    assert_eq!(run("show try_to_i32(\"2147483648\")\n"), "none\n");
    assert_eq!(run("show try_to_f32(\"1.5\")\n"), "some(1.5)\n");
    assert_eq!(run("show try_to_f32(\"nan\")\n"), "none\n");
    assert_eq!(run("show try_to_f32(\"1e99\")\n"), "none\n");
    assert_eq!(run("show try_to_f32(\"x\")\n"), "none\n");
}

#[test]
fn test_try_to_i32_with_a_default() {
    assert_eq!(run("show unwrap_or(try_to_i32(\"abc\"), 0) + 1\n"), "1\n");
    assert_eq!(run("show unwrap_or(try_to_i32(\"41\"), 0) + 1\n"), "42\n");
}

#[test]
fn test_try_ask() {
    let source = "\
show try_ask(\"a? \")
show try_ask(\"b? \")
show try_ask(\"c? \")
";

    assert_eq!(
        run_with_input(source, "one\ntwo\n"),
        "a? some(\"one\")\nb? some(\"two\")\nc? none\n"
    );
}

#[test]
fn test_try_ask_without_input_is_none_not_an_error() {
    assert_eq!(run("show try_ask(\"\")\n"), "none\n");
}

#[test]
fn test_reading_until_the_input_ends() {
    let source = "\
var total be 0
var running be true
repeat while running:
    let line be try_ask(\"\")
    when is_none(line):
        set running to false
    otherwise:
        set total to total + unwrap_or(try_to_i32(unwrap(line)), 0)
show total
";

    assert_eq!(run_with_input(source, "1\nx\n20\n300"), "321\n");
}

#[test]
fn test_try_read_file() {
    let dir = folder("try-read");

    std::fs::write(dir.join("a.txt"), "hello\nworld\n").unwrap();

    let path = path_in(&dir, "a.txt");
    let missing = path_in(&dir, "none.txt");

    assert_eq!(
        run(&format!("show try_read_file(\"{path}\")\n")),
        "ok(\"hello\\nworld\\n\")\n"
    );
    assert_eq!(
        run(&format!("show try_read_lines(\"{path}\")\n")),
        "ok([\"hello\", \"world\"])\n"
    );

    let shown = run(&format!("show try_read_file(\"{missing}\")\n"));

    assert!(
        shown.starts_with(&format!("fail(\"file `{missing}`: ")),
        "shown: {shown}"
    );

    let shown = run(&format!("show is_fail(try_read_lines(\"{missing}\"))\n"));

    assert_eq!(shown, "true\n");
}

#[test]
fn test_the_failure_message_is_the_same_as_the_plain_error() {
    let dir = folder("same-message");
    let missing = path_in(&dir, "none.txt");
    let plain = runtime_error(&format!("show read_file(\"{missing}\")\n"));
    let tried = run(&format!(
        "let r: Result[String] be try_read_file(\"{missing}\")\nshow error_of(r)\n"
    ));

    assert_eq!(tried.trim_end(), plain);
}

#[test]
fn test_a_file_that_is_not_text_is_a_failure() {
    let dir = folder("binary");

    std::fs::write(dir.join("b.bin"), [0xff_u8, 0xfe]).unwrap();

    let path = path_in(&dir, "b.bin");
    let shown = run(&format!("show try_read_file(\"{path}\")\n"));

    assert!(shown.contains("not valid UTF-8"), "shown: {shown}");
}

#[test]
fn test_try_write_functions() {
    let dir = folder("try-write");
    let path = path_in(&dir, "a.txt");
    let bad = path_in(&dir, "no-folder/a.txt");
    let source = format!(
        "\
show try_write_file(\"{path}\", \"a\\n\")
show try_append_file(\"{path}\", \"b\\n\")
show try_write_lines(\"{path}2\", [\"x\", \"y\"])
show is_fail(try_write_file(\"{bad}\", \"z\"))
show is_fail(try_append_file(\"{bad}\", \"z\"))
show is_fail(try_write_lines(\"{bad}\", []))
show read_file(\"{path}\")
show read_file(\"{path}2\")
"
    );

    assert_eq!(
        run(&source),
        "ok(true)\nok(true)\nok(true)\ntrue\ntrue\ntrue\na\nb\n\nx\ny\n\n"
    );
}

#[test]
fn test_a_try_function_does_not_hide_other_errors() {
    // Division by zero inside an argument is still a runtime error.
    let message = runtime_error("let z be 0\nshow try_to_i32(text(1 / z))\n");

    assert!(message.contains("division by zero"), "message: {message}");
}

#[test]
fn test_try_functions_give_the_plain_value_when_they_work() {
    let dir = folder("works");
    let path = path_in(&dir, "a.txt");
    let source = format!(
        "\
let r: Result[bool] be try_write_file(\"{path}\", \"1\\n2\\n\")
when is_ok(r):
    let lines be unwrap(try_read_lines(\"{path}\"))
    show length(lines)
"
    );

    assert_eq!(run(&source), "2\n");
}

// ----------------------------------------------------------
// first, last and pop
// ----------------------------------------------------------

#[test]
fn test_first_and_last() {
    let source = "\
let xs: List[i32] be [1, 2, 3]
let none_yet: List[i32] be []
show first(xs)
show last(xs)
show first(none_yet)
show last(none_yet)
";

    assert_eq!(run(source), "some(1)\nsome(3)\nnone\nnone\n");
}

#[test]
fn test_pop_removes_and_returns_the_last() {
    let source = "\
var xs: List[i32] be [1, 2, 3]
show pop(xs)
show xs
show pop(xs)
show pop(xs)
show pop(xs)
show xs
";

    assert_eq!(run(source), "some(3)\n[1, 2]\nsome(2)\nsome(1)\nnone\n[]\n");
}

#[test]
fn test_pop_as_a_statement() {
    assert_eq!(
        run("var xs: List[i32] be [1, 2]\npop(xs)\nshow xs\n"),
        "[1]\n"
    );
}

#[test]
fn test_pop_leaves_copies_alone() {
    let source = "\
var a: List[i32] be [1, 2]
let b be a
pop(a)
show a
show b
";

    assert_eq!(run(source), "[1]\n[1, 2]\n");
}

#[test]
fn test_a_stack_made_of_a_list() {
    let source = "\
var stack: List[String] be []
append(stack, \"a\")
append(stack, \"b\")
append(stack, \"c\")
var out: List[String] be []
var more be true
repeat while more:
    let top = pop(stack)
    when is_none(top):
        set more to false
    otherwise:
        append(out, unwrap(top))
show join(out, \"\")
";

    // `let x = ...` is not MeliLang: the error is reported, not a crash.
    assert!(compile(source).is_err());

    let fixed = source.replace("let top = pop(stack)", "let top be pop(stack)");

    assert_eq!(run(&fixed), "cba\n");
}

#[test]
fn test_first_of_a_list_of_lists() {
    let source = "\
var grid: List[List[i32]] be [[1, 2], [3]]
show first(grid)
show unwrap(last(grid))
show pop(grid)
show length(grid)
";

    assert_eq!(run(source), "some([1, 2])\n[3]\nsome([3])\n1\n");
}