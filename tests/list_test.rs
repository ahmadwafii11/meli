// `List[T]`, `append`, `[]`, `split`, `join`, `lines`, `read_lines` and `write_lines`.

use std::path::{Path, PathBuf};

use melilang::driver::{compile, run_source, RunError};
use melilang::parser::parse;
use melilang::semantic::{check, SemanticErrorKind, Type};

fn run(source: &str) -> String {
    let mut output = Vec::new();

    if let Err(error) = run_source(source, &mut output) {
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

// The errors from name resolution, or else from type checking.
fn type_errors(source: &str) -> Vec<SemanticErrorKind> {
    let program = parse(source).unwrap();

    check(&program)
        .unwrap_err()
        .into_iter()
        .map(|error| error.kind)
        .collect()
}

fn list_of(element: Type) -> Type {
    Type::List(Box::new(element))
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("meli-list-test-{}-{name}", std::process::id()));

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
fn test_list_types_can_be_written() {
    assert!(compile("let a: List[i32] be []\n").is_ok());
    assert!(compile("let a: List[String] be [\"x\"]\n").is_ok());
    assert!(compile("let a: List[List[i32]] be [[], [1, 2]]\n").is_ok());
    assert!(compile("let a: List[Array[i32, 2]] be [[1, 2], [3, 4]]\n").is_ok());
    assert!(compile("let a: List[Tensor[f32, 2]] be [[1.0, 2.0]]\n").is_ok());
}

#[test]
fn test_list_type_arguments() {
    assert!(matches!(
        type_errors("let a: List be 1\n")[..],
        [SemanticErrorKind::UnsupportedType { .. }] | [SemanticErrorKind::UnknownType { .. }]
    ));
    assert!(matches!(
        type_errors("let a: List[i32, 3] be []\n")[..],
        [SemanticErrorKind::InvalidTypeArguments { .. }]
    ));
    assert!(matches!(
        type_errors("let a: List[3] be []\n")[..],
        [SemanticErrorKind::InvalidTypeArguments { .. }]
    ));
}

#[test]
fn test_an_empty_list_needs_a_known_type() {
    assert_eq!(
        type_errors("let a be []\n"),
        vec![SemanticErrorKind::EmptyArrayLiteral]
    );
    assert_eq!(
        type_errors("show []\n"),
        vec![SemanticErrorKind::EmptyArrayLiteral]
    );
    assert!(compile("let a: List[i32] be []\n").is_ok());
    assert!(compile("var a: List[i32] be [1]\nset a to []\n").is_ok());
}

#[test]
fn test_an_empty_literal_is_still_not_an_array() {
    assert_eq!(
        type_errors("let a: Array[i32, 1] be []\n"),
        vec![SemanticErrorKind::EmptyArrayLiteral]
    );
}

#[test]
fn test_a_literal_stays_an_array_without_a_list_type() {
    assert_eq!(
        type_errors(
            "let a: List[i32] be 1\nlet b: Array[i32, 2] be [1, 2]\nlet c: List[i32] be b\n"
        ),
        vec![
            SemanticErrorKind::TypeMismatch {
                expected: list_of(Type::I32),
                found: Type::I32
            },
            SemanticErrorKind::TypeMismatch {
                expected: list_of(Type::I32),
                found: Type::Array(Box::new(Type::I32), 2)
            }
        ]
    );
}

#[test]
fn test_list_elements_are_checked() {
    assert_eq!(
        type_errors("let a: List[i32] be [1, \"x\"]\n"),
        vec![SemanticErrorKind::TypeMismatch {
            expected: Type::I32,
            found: Type::String
        }]
    );
    assert_eq!(
        type_errors("let a: List[f32] be [1]\n").len(),
        1,
        "no implicit conversion in lists either"
    );
    assert!(!type_errors("let a: List[List[i32]] be [[1], [\"x\"]]\n").is_empty());
}

#[test]
fn test_lists_and_arrays_are_different_types() {
    assert!(!type_errors("let a: Array[i32, 2] be [1, 2]\nlet b: List[i32] be a\n").is_empty());
    assert!(!type_errors("let a: List[i32] be [1, 2]\nlet b: Array[i32, 2] be a\n").is_empty());
    assert!(!type_errors("let a: List[i32] be []\nlet b: List[f32] be a\n").is_empty());
}

#[test]
fn test_lists_in_functions() {
    let source = "\
define function first(xs: List[i32]) returns i32:
    return xs[0]

define function make() returns List[String]:
    return [\"a\"]

define function empty() returns List[i32]:
    return []

let n: i32 be first([4, 5])
let s: List[String] be make()
let e: List[i32] be empty()
";

    assert!(compile(source).is_ok());
}

#[test]
fn test_an_array_is_not_accepted_where_a_list_is_wanted() {
    let source = "\
define function first(xs: List[i32]) returns i32:
    return xs[0]

let a: Array[i32, 2] be [1, 2]
show first(a)
";

    assert!(!type_errors(source).is_empty());
}

#[test]
fn test_indexing_loops_and_length_on_lists() {
    let source = "\
let xs: List[String] be [\"a\", \"b\"]
let first: String be xs[0]
let n: i32 be length(xs)
repeat for each x in xs:
    let y: String be x
";

    assert!(compile(source).is_ok());
    assert!(!type_errors("let xs: List[i32] be [1]\nlet f: f32 be xs[0]\n").is_empty());
    assert!(!type_errors("let xs: List[i32] be [1]\nshow xs[\"a\"]\n").is_empty());
}

#[test]
fn test_a_constant_index_is_not_checked_for_lists() {
    // The length of a list is not known before the program runs.
    assert!(compile("let xs: List[i32] be []\nshow xs[5]\n").is_ok());
}

#[test]
fn test_lists_can_be_compared() {
    assert!(compile("let a: List[i32] be []\nshow a is equal to [1]\n").is_ok());
    assert!(compile("let a: List[i32] be []\nshow [1] is not equal to a\n").is_ok());
    assert!(
        compile("let a: List[i32] be []\nlet b: List[i32] be []\nshow a is equal to b\n").is_ok()
    );
    assert!(!type_errors("let a: List[i32] be []\nshow a is equal to [\"x\"]\n").is_empty());
    assert!(!type_errors("let a: List[i32] be []\nshow a is less than a\n").is_empty());
}

// ----------------------------------------------------------
// append
// ----------------------------------------------------------

#[test]
fn test_append_types() {
    assert!(compile("var a: List[i32] be []\nappend(a, 1)\n").is_ok());
    assert!(compile("var a: List[List[i32]] be []\nappend(a, [])\nappend(a, [1, 2])\n").is_ok());
    assert_eq!(
        type_errors("var a: List[i32] be []\nappend(a, \"x\")\n"),
        vec![SemanticErrorKind::ArgumentTypeMismatch {
            function: "append".to_string(),
            position: 2,
            expected: Type::I32,
            found: Type::String
        }]
    );
}

#[test]
fn test_append_needs_a_list() {
    assert_eq!(
        type_errors("var a be [1, 2]\nappend(a, 3)\n"),
        vec![SemanticErrorKind::ExpectedList {
            found: Type::Array(Box::new(Type::I32), 2)
        }]
    );
    assert_eq!(
        type_errors("var a be 1\nappend(a, 3)\n"),
        vec![SemanticErrorKind::ExpectedList { found: Type::I32 }]
    );
}

#[test]
fn test_append_needs_a_var() {
    assert_eq!(
        type_errors("let a: List[i32] be []\nappend(a, 1)\n"),
        vec![SemanticErrorKind::AppendToImmutable {
            name: "a".to_string()
        }]
    );
    assert_eq!(
        type_errors("define function f(xs: List[i32]):\n    append(xs, 1)\n"),
        vec![SemanticErrorKind::AppendToImmutable {
            name: "xs".to_string()
        }]
    );
    assert_eq!(
        type_errors("repeat for each i in 0..2:\n    append(i, 1)\n"),
        vec![SemanticErrorKind::AppendToImmutable {
            name: "i".to_string()
        }]
    );
}

#[test]
fn test_append_needs_a_name() {
    assert_eq!(
        type_errors("var a: List[List[i32]] be [[]]\nappend(a[0], 1)\n"),
        vec![SemanticErrorKind::AppendTargetNotVariable]
    );
    assert_eq!(
        type_errors("append([1], 1)\n"),
        vec![SemanticErrorKind::AppendTargetNotVariable]
    );
}

#[test]
fn test_append_reports_an_unknown_name_once() {
    assert_eq!(
        type_errors("append(nothing, 1)\n"),
        vec![SemanticErrorKind::UndefinedName {
            name: "nothing".to_string()
        }]
    );
}

#[test]
fn test_append_returns_nothing() {
    assert_eq!(
        type_errors("var a: List[i32] be []\nlet x be append(a, 1)\n"),
        vec![SemanticErrorKind::VoidValue]
    );
}

#[test]
fn test_append_takes_two_arguments() {
    assert!(compile("var a: List[i32] be []\nappend(a)\n").is_err());
    assert!(compile("var a: List[i32] be []\nappend(a, 1, 2)\n").is_err());
}

#[test]
fn test_a_program_can_hide_append() {
    let source = "\
define function append(x: i32, y: i32) returns i32:
    return x + y

let n: i32 be append(1, 2)
show n
";

    assert_eq!(run(source), "3\n");
}

#[test]
fn test_a_function_cannot_append_to_a_list_outside() {
    let source = "var a: List[i32] be []\ndefine function f():\n    append(a, 1)\n";

    assert!(matches!(
        type_errors(source)[..],
        [SemanticErrorKind::OuterVariableInFunction { .. }]
    ));
}

// ----------------------------------------------------------
// Running lists
// ----------------------------------------------------------

#[test]
fn test_append_and_show() {
    let source = "\
var xs: List[i32] be []
append(xs, 1)
append(xs, 2)
append(xs, 3)
show xs
show length(xs)
";

    assert_eq!(run(source), "[1, 2, 3]\n3\n");
}

#[test]
fn test_an_empty_list_shows_as_brackets() {
    assert_eq!(
        run("let xs: List[i32] be []\nshow xs\nshow length(xs)\n"),
        "[]\n0\n"
    );
    assert_eq!(run("let xs: List[i32] be []\nshow text(xs)\n"), "[]\n");
    assert_eq!(
        run("let xs: List[String] be []\nshow f\"<{xs}>\"\n"),
        "<[]>\n"
    );
}

#[test]
fn test_lists_are_values() {
    let source = "\
var a: List[i32] be [1]
let b be a
append(a, 2)
var c be a
append(c, 3)
show a
show b
show c
";

    assert_eq!(run(source), "[1, 2]\n[1]\n[1, 2, 3]\n");
}

#[test]
fn test_a_list_passed_to_a_function_is_a_copy() {
    let source = "\
define function grow(xs: List[i32]) returns List[i32]:
    var ys be xs
    append(ys, 99)
    return ys

var a: List[i32] be [1]
let b be grow(a)
show a
show b
";

    assert_eq!(run(source), "[1]\n[1, 99]\n");
}

#[test]
fn test_append_inside_a_function_and_a_loop() {
    let source = "\
define function squares(n: i32) returns List[i32]:
    var out: List[i32] be []
    repeat for each i in 0..n:
        append(out, i * i)
    return out

show squares(5)
show length(squares(0))
";

    assert_eq!(run(source), "[0, 1, 4, 9, 16]\n0\n");
}

#[test]
fn test_append_value_is_evaluated_once_and_in_order() {
    let source = "\
define function next(n: i32) returns i32:
    show f\"called {n}\"
    return n

var xs: List[i32] be []
append(xs, next(1))
append(xs, next(2))
show xs
";

    assert_eq!(run(source), "called 1\ncalled 2\n[1, 2]\n");
}

#[test]
fn test_index_and_assign_in_a_list() {
    let source = "\
var xs: List[i32] be [10, 20, 30]
set xs[1] to 25
show xs[0] + xs[1] + xs[2]
append(xs, 40)
show xs[3]
";

    assert_eq!(run(source), "65\n40\n");
}

#[test]
fn test_list_index_out_of_bounds_is_a_runtime_error() {
    let message = runtime_error("let xs: List[i32] be []\nshow xs[0]\n");

    assert!(message.contains("out of bounds"), "message: {message}");

    let message = runtime_error("var xs: List[i32] be [1]\nset xs[1] to 5\n");

    assert!(message.contains("out of bounds"), "message: {message}");
}

#[test]
fn test_a_nested_list() {
    let source = "\
var grid: List[List[i32]] be [[], [1]]
append(grid, [7, 8])
set grid[0] to [5]
set grid[2][1] to 9
show grid
show grid[2][1]
show length(grid[1])
";

    assert_eq!(run(source), "[[5], [1], [7, 9]]\n9\n1\n");
}

#[test]
fn test_looping_over_a_list_that_changes() {
    // The loop works on the list as it was when the loop began.
    let source = "\
var xs: List[i32] be [1, 2]
repeat for each x in xs:
    append(xs, x * 10)
show xs
";

    assert_eq!(run(source), "[1, 2, 10, 20]\n");
}

#[test]
fn test_loop_over_a_list_with_break_and_continue() {
    let source = "\
let xs: List[String] be [\"a\", \"skip\", \"b\", \"stop\", \"c\"]
repeat for each x in xs:
    when x is equal to \"skip\":
        continue
    when x is equal to \"stop\":
        break
    show x
";

    assert_eq!(run(source), "a\nb\n");
}

#[test]
fn test_lists_compare_by_content() {
    let source = "\
var a: List[i32] be []
append(a, 1)
show a is equal to [1]
show a is equal to [1, 2]
show a is not equal to [2]
let b: List[i32] be [1]
show a is equal to b
";

    assert_eq!(run(source), "true\nfalse\ntrue\ntrue\n");
}

#[test]
fn test_a_list_of_strings_shows_quotes() {
    assert_eq!(
        run("let xs: List[String] be [\"a\", \"b\"]\nshow xs\n"),
        "[\"a\", \"b\"]\n"
    );
}

#[test]
fn test_set_a_whole_list() {
    let source = "\
var xs: List[i32] be [1, 2]
set xs to []
append(xs, 7)
show xs
";

    assert_eq!(run(source), "[7]\n");
}

#[test]
fn test_a_list_that_grows_too_far_is_stopped() {
    // 2^23 lines are already there; appending past 10 million is refused.
    let source = "\
var text be \"\\n\"
repeat for each i in 0..23:
    set text to text + text
var xs be lines(text)
repeat while true:
    append(xs, \"\")
";
    let message = runtime_error(source);

    assert!(
        message.contains("more than 10000000 elements"),
        "message: {message}"
    );
}

#[test]
fn test_split_and_lines_are_limited_too() {
    // 2^24 separators give more than 10 million pieces.
    let source = "\
var text be \",\"
repeat for each i in 0..24:
    set text to text + text
show length(split(text, \",\"))
";

    assert!(runtime_error(source).contains("more than 10000000 elements"));
}

// ----------------------------------------------------------
// split, join, lines
// ----------------------------------------------------------

#[test]
fn test_split() {
    assert_eq!(
        run("show split(\"a,b,c\", \",\")\n"),
        "[\"a\", \"b\", \"c\"]\n"
    );
    assert_eq!(
        run("show split(\"a,,b\", \",\")\n"),
        "[\"a\", \"\", \"b\"]\n"
    );
    assert_eq!(run("show split(\",a,\", \",\")\n"), "[\"\", \"a\", \"\"]\n");
    assert_eq!(run("show split(\"\", \",\")\n"), "[\"\"]\n");
    assert_eq!(run("show split(\"abc\", \"x\")\n"), "[\"abc\"]\n");
    assert_eq!(
        run("show split(\"a--b--c\", \"--\")\n"),
        "[\"a\", \"b\", \"c\"]\n"
    );
    assert_eq!(run("show split(\"é🧡日\", \"🧡\")\n"), "[\"é\", \"日\"]\n");
}

#[test]
fn test_split_needs_a_separator() {
    assert_eq!(
        runtime_error("show split(\"abc\", \"\")\n"),
        "`split` needs a separator that is not empty"
    );
}

#[test]
fn test_split_gives_a_list_of_strings() {
    assert!(compile("let w: List[String] be split(\"a b\", \" \")\n").is_ok());
    assert!(!type_errors("let w: List[i32] be split(\"a b\", \" \")\n").is_empty());
    assert!(!type_errors("show split(1, \",\")\n").is_empty());
    assert!(!type_errors("show split(\"a\", 'c')\n").is_empty());
}

#[test]
fn test_join() {
    assert_eq!(run("show join([\"a\", \"b\", \"c\"], \"-\")\n"), "a-b-c\n");
    assert_eq!(run("show join([\"a\"], \"-\")\n"), "a\n");
    assert_eq!(run("show join([], \"-\")\n"), "\n");
    assert_eq!(run("show length(join([\"a\", \"b\"], \"\"))\n"), "2\n");
}

#[test]
fn test_join_arguments() {
    assert!(!type_errors("show join([1, 2], \"-\")\n").is_empty());
    assert!(!type_errors("show join(\"ab\", \"-\")\n").is_empty());
    // An array of Strings is not a List.
    assert!(!type_errors("let a: Array[String, 1] be [\"x\"]\nshow join(a, \"-\")\n").is_empty());
}

#[test]
fn test_join_and_split_round_trip() {
    let source = "\
let words be split(\"one two three\", \" \")
show join(words, \"+\")
show length(words)
";

    assert_eq!(run(source), "one+two+three\n3\n");
}

#[test]
fn test_join_is_limited_like_other_strings() {
    let source = "\
var big be \"abcdefgh\"
repeat for each i in 0..21:
    set big to big + big
let xs: List[String] be [big, big]
show length(join(xs, \"\"))
";

    assert!(runtime_error(source).contains("longer than"));
}

#[test]
fn test_lines() {
    assert_eq!(
        run("show lines(\"a\\nb\\nc\")\n"),
        "[\"a\", \"b\", \"c\"]\n"
    );
    assert_eq!(run("show lines(\"a\\nb\\n\")\n"), "[\"a\", \"b\"]\n");
    assert_eq!(run("show lines(\"a\\r\\nb\\r\\n\")\n"), "[\"a\", \"b\"]\n");
    assert_eq!(run("show lines(\"a\\n\\nb\")\n"), "[\"a\", \"\", \"b\"]\n");
    assert_eq!(run("show length(lines(\"\"))\n"), "0\n");
    assert_eq!(run("show length(lines(\"\\n\"))\n"), "1\n");
}

#[test]
fn test_lines_arguments() {
    assert!(compile("let l: List[String] be lines(\"a\")\n").is_ok());
    assert!(!type_errors("show lines(5)\n").is_empty());
}

#[test]
fn test_numbers_from_text() {
    let source = "\
let parts be split(\"3,4,5\", \",\")
var total be 0
repeat for each part in parts:
    set total to total + to_i32(part)
show total
";

    assert_eq!(run(source), "12\n");
}

// ----------------------------------------------------------
// Files by line
// ----------------------------------------------------------

#[test]
fn test_write_lines_then_read_lines() {
    let dir = folder("round-trip");
    let path = path_in(&dir, "a.txt");
    let source = format!(
        "write_lines(\"{path}\", [\"one\", \"two\", \"\", \"four\"])\nshow read_lines(\"{path}\")\nshow length(read_lines(\"{path}\"))\n"
    );

    assert_eq!(run(&source), "[\"one\", \"two\", \"\", \"four\"]\n4\n");
    assert_eq!(
        std::fs::read_to_string(dir.join("a.txt")).unwrap(),
        "one\ntwo\n\nfour\n"
    );
}

#[test]
fn test_write_lines_replaces_the_file_and_an_empty_list_empties_it() {
    let dir = folder("replace");
    let path = path_in(&dir, "a.txt");
    let source = format!(
        "write_lines(\"{path}\", [\"a\", \"b\"])\nlet none: List[String] be []\nwrite_lines(\"{path}\", none)\nshow length(read_lines(\"{path}\"))\nshow length(read_file(\"{path}\"))\n"
    );

    assert_eq!(run(&source), "0\n0\n");
}

#[test]
fn test_write_lines_takes_an_empty_literal() {
    let dir = folder("literal");
    let path = path_in(&dir, "a.txt");

    assert_eq!(
        run(&format!(
            "write_lines(\"{path}\", [])\nshow file_exists(\"{path}\")\n"
        )),
        "true\n"
    );
}

#[test]
fn test_read_lines_reads_files_made_elsewhere() {
    let dir = folder("crlf");

    std::fs::write(dir.join("w.txt"), "x\r\ny\r\n").unwrap();

    let path = path_in(&dir, "w.txt");

    assert_eq!(
        run(&format!("show read_lines(\"{path}\")\n")),
        "[\"x\", \"y\"]\n"
    );
}

#[test]
fn test_read_lines_of_a_missing_file_is_an_error() {
    let dir = folder("missing");
    let path = path_in(&dir, "nothing.txt");
    let message = runtime_error(&format!("show read_lines(\"{path}\")\n"));

    assert!(
        message.starts_with(&format!("file `{path}`: ")),
        "message: {message}"
    );
}

#[test]
fn test_file_by_line_types() {
    assert!(
        compile("write_lines(\"a\", [\"x\"])\nlet l: List[String] be read_lines(\"a\")\n").is_ok()
    );
    assert!(!type_errors("write_lines(\"a\", [1])\n").is_empty());
    assert!(!type_errors("write_lines(\"a\", \"text\")\n").is_empty());
    assert_eq!(
        type_errors("let x be write_lines(\"a\", [])\n"),
        vec![SemanticErrorKind::VoidValue]
    );
}

#[test]
fn test_a_whole_program_reading_a_csv() {
    let dir = folder("csv");
    let path = path_in(&dir, "data.csv");

    std::fs::write(dir.join("data.csv"), "a,1\nb,2\nc,39\n").unwrap();

    let source = format!(
        "\
var names: List[String] be []
var total be 0

repeat for each row in read_lines(\"{path}\"):
    let cells be split(row, \",\")
    append(names, cells[0])
    set total to total + to_i32(cells[1])

show join(names, \" \")
show total
"
    );

    assert_eq!(run(&source), "a b c\n42\n");
}