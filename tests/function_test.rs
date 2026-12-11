// Functions as values, `sort_by`, `sort_with`, `sum`, `min`, `max`, `count` and `unique`.

mod common;

use common::tree;
use melilang::driver::{compile, run_source, RunError};
use melilang::parser::{parse, parse_recovering};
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

fn type_errors(source: &str) -> Vec<SemanticErrorKind> {
    let program = parse(source).unwrap();

    check(&program)
        .unwrap_err()
        .into_iter()
        .map(|error| error.kind)
        .collect()
}

fn function(parameters: Vec<Type>, result: Type) -> Type {
    Type::Function(parameters, Box::new(result))
}

fn list_of(element: Type) -> Type {
    Type::List(Box::new(element))
}

const FUNCTIONS: &str = "\
define function double(n: i32) returns i32:
    return n * 2

define function add(a: i32, b: i32) returns i32:
    return a + b

define function descending(a: i32, b: i32) returns i32:
    return b - a

define function length_of(text: String) returns i32:
    return length(text)

define function say(n: i32):
    show n
";

// ----------------------------------------------------------
// Syntax
// ----------------------------------------------------------

#[test]
fn test_parse_function_types() {
    assert_eq!(
        tree("let f: Function[i32 -> i32] be double\n"),
        "(let f: Function[i32 -> i32] double)"
    );
    assert_eq!(
        tree("let f: Function[i32, String -> bool] be g\n"),
        "(let f: Function[i32, String -> bool] g)"
    );
    assert_eq!(
        tree("let f: Function[-> i32] be g\n"),
        "(let f: Function[ -> i32] g)"
    );
    assert_eq!(
        tree("let f: List[Function[i32 -> i32]] be []\n"),
        "(let f: List[Function[i32 -> i32]] (array))"
    );
}

#[test]
fn test_function_types_need_an_arrow_and_a_result() {
    for source in [
        "let f: Function[i32] be g\n",
        "let f: Function[i32 ->] be g\n",
        "let f: Function[i32 -> i32 be g\n",
        "let f: Function[, i32 -> i32] be g\n",
    ] {
        assert_eq!(parse_recovering(source).1.len(), 1, "{source}");
    }
}

#[test]
fn test_function_is_not_a_type_name_by_itself() {
    assert_eq!(
        type_errors("let f: Function be 1\n"),
        vec![SemanticErrorKind::UnknownType {
            name: "Function".to_string()
        }]
    );
}

// ----------------------------------------------------------
// Function values
// ----------------------------------------------------------

#[test]
fn test_a_function_name_is_a_value() {
    let source = format!(
        "{FUNCTIONS}let f be double\nshow f(4)\nlet g: Function[i32, i32 -> i32] be add\nshow g(1, 2)\n"
    );

    assert_eq!(run(&source), "8\n3\n");
}

#[test]
fn test_functions_as_arguments_results_and_elements() {
    let source = format!(
        "{FUNCTIONS}\
define function apply(f: Function[i32 -> i32], x: i32) returns i32:
    return f(x)

define function pick() returns Function[i32 -> i32]:
    return double

let fs: List[Function[i32 -> i32]] be [double, double]
show apply(double, 5)
show pick()(6)
show fs[1](7)
show length(fs)
"
    );

    assert_eq!(run(&source), "10\n12\n14\n2\n");
}

#[test]
fn test_a_function_can_call_itself_through_a_value() {
    let source = "\
define function countdown(n: i32) returns i32:
    when n is less than 1:
        return 0
    let again: Function[i32 -> i32] be countdown
    return 1 + again(n - 1)

show countdown(5)
";

    assert_eq!(run(source), "5\n");
}

#[test]
fn test_a_parameter_hides_a_function_of_the_same_name() {
    let source = format!(
        "{FUNCTIONS}\
define function twice(double: Function[i32 -> i32], x: i32) returns i32:
    return double(double(x))

define function negate(n: i32) returns i32:
    return 0 - n

show twice(negate, 5)
show double(3)
"
    );

    assert_eq!(run(&source), "5\n6\n");
}

#[test]
fn test_a_function_value_shows_its_name() {
    let source = format!("{FUNCTIONS}show double\nshow f\"{{double}}\"\nshow text(add)\n");

    assert_eq!(
        run(&source),
        "<function double>\n<function double>\n<function add>\n"
    );
}

#[test]
fn test_function_values_cannot_be_compared() {
    let source = format!("{FUNCTIONS}show double is equal to double\n");

    assert_eq!(
        type_errors(&source),
        vec![SemanticErrorKind::InvalidOperandType {
            operator: "is equal to",
            found: function(vec![Type::I32], Type::I32)
        }]
    );
}

#[test]
fn test_the_function_type_is_checked() {
    let wrong_result = format!("{FUNCTIONS}let f: Function[i32 -> bool] be double\n");
    let wrong_parameter = format!("{FUNCTIONS}let f: Function[String -> i32] be double\n");
    let wrong_count = format!("{FUNCTIONS}let f: Function[i32, i32 -> i32] be double\n");

    for source in [wrong_result, wrong_parameter, wrong_count] {
        assert_eq!(
            type_errors(&source),
            vec![SemanticErrorKind::TypeMismatch {
                expected: match source.rsplit("let f: ").next().unwrap() {
                    s if s.starts_with("Function[i32 -> bool]") => {
                        function(vec![Type::I32], Type::Bool)
                    }
                    s if s.starts_with("Function[String") => {
                        function(vec![Type::String], Type::I32)
                    }
                    _ => function(vec![Type::I32, Type::I32], Type::I32),
                },
                found: function(vec![Type::I32], Type::I32)
            }],
            "{source}"
        );
    }
}

#[test]
fn test_a_function_without_a_result_is_not_a_value() {
    let source = format!("{FUNCTIONS}let s be say\n");

    assert_eq!(
        type_errors(&source),
        vec![SemanticErrorKind::FunctionWithoutResult {
            name: "say".to_string()
        }]
    );
}

#[test]
fn test_a_builtin_is_not_a_value() {
    assert_eq!(
        type_errors("let f be length\n"),
        vec![SemanticErrorKind::NotAValue {
            name: "length".to_string()
        }]
    );
}

#[test]
fn test_calling_a_function_value_checks_the_arguments() {
    let source = format!("{FUNCTIONS}let f be double\nshow f(\"a\")\n");

    assert_eq!(
        type_errors(&source),
        vec![SemanticErrorKind::ArgumentTypeMismatch {
            function: "f".to_string(),
            position: 1,
            expected: Type::I32,
            found: Type::String
        }]
    );

    let source = format!("{FUNCTIONS}let f be double\nshow f(1, 2)\n");

    assert_eq!(
        type_errors(&source),
        vec![SemanticErrorKind::WrongArgumentCount {
            name: "f".to_string(),
            expected: 1,
            found: 2
        }]
    );
}

#[test]
fn test_calling_something_that_is_not_a_function() {
    assert_eq!(
        type_errors("let x be 1\nshow x(2)\n"),
        vec![SemanticErrorKind::ExpressionNotCallable { found: Type::I32 }]
    );
}

#[test]
fn test_a_function_value_keeps_working_after_the_variable_is_reassigned() {
    let source = format!(
        "{FUNCTIONS}\
var f: Function[i32 -> i32] be double
show f(2)
define function triple(n: i32) returns i32:
    return n * 3

set f to triple
show f(2)
"
    );

    assert_eq!(run(&source), "4\n6\n");
}

#[test]
fn test_a_runtime_error_inside_a_function_value() {
    let source = "\
define function boom(n: i32) returns i32:
    return n / 0

let f be boom
show f(1)
";

    assert!(runtime_error(source).contains("zero"));
}

#[test]
fn test_recursion_through_values_is_limited() {
    let source = "\
define function forever(n: i32) returns i32:
    let again: Function[i32 -> i32] be forever
    return again(n + 1)

show forever(0)
";

    assert!(runtime_error(source).contains("1000"));
}

// ----------------------------------------------------------
// sort_by / sort_with
// ----------------------------------------------------------

#[test]
fn test_sort_by_a_key() {
    let source = format!(
        "{FUNCTIONS}\
var words: List[String] be [\"pear\", \"fig\", \"banana\", \"kiwi\", \"plum\"]
sort_by(words, length_of)
show words
"
    );

    // Equal keys keep their order: "pear" before "kiwi" before "plum".
    assert_eq!(
        run(&source),
        "[\"fig\", \"pear\", \"kiwi\", \"plum\", \"banana\"]\n"
    );
}

#[test]
fn test_sort_with_a_comparison() {
    let source = format!(
        "{FUNCTIONS}var xs: List[i32] be [3, 1, 4, 1, 5]\nsort_with(xs, descending)\nshow xs\n"
    );

    assert_eq!(run(&source), "[5, 4, 3, 1, 1]\n");
}

#[test]
fn test_sort_with_is_stable() {
    let source = "\
define function by_tens(a: i32, b: i32) returns i32:
    return a / 10 - b / 10

var xs: List[i32] be [25, 11, 21, 15, 12, 28]
sort_with(xs, by_tens)
show xs
";

    assert_eq!(run(source), "[11, 15, 12, 25, 21, 28]\n");
}

#[test]
fn test_sorted_by_and_sorted_with_return_new_lists() {
    let source = format!(
        "{FUNCTIONS}\
let xs: List[i32] be [2, 9, 4]
let a: Array[i32, 3] be [5, 7, 6]
show sorted_with(xs, descending)
show sorted_by(xs, double)
show sorted_with(a, descending)
show xs
"
    );

    assert_eq!(run(&source), "[9, 4, 2]\n[2, 4, 9]\n[7, 6, 5]\n[2, 9, 4]\n");
}

#[test]
fn test_sorting_with_a_key_of_every_sortable_type() {
    let source = "\
define function as_float(n: i32) returns f32:
    return 1.0 / to_f32(text(n))

define function same_char(c: char) returns char:
    return c

define function name_of(n: i32) returns String:
    return text(n)

show sorted_by([1, 2, 4], as_float)
show sorted_by(['b', 'a'], same_char)
show sorted_by([10, 9, 100], name_of)
";

    assert_eq!(run(source), "[4, 2, 1]\n['a', 'b']\n[10, 100, 9]\n");
}

#[test]
fn test_sort_by_works_on_any_element_type() {
    let source = "\
define function size(xs: List[i32]) returns i32:
    return length(xs)

define function by_size(a: List[i32], b: List[i32]) returns i32:
    return length(a) - length(b)

var lists: List[List[i32]] be [[1, 2, 3], [4], [5, 6]]
sort_by(lists, size)
show lists
sort_with(lists, by_size)
show lists
";

    assert_eq!(
        run(source),
        "[[4], [5, 6], [1, 2, 3]]\n[[4], [5, 6], [1, 2, 3]]\n"
    );
}

#[test]
fn test_sort_by_on_an_inner_list_and_an_empty_list() {
    let source = format!(
        "{FUNCTIONS}\
var rows: List[List[i32]] be [[3, 1, 2]]
sort_with(rows[0], descending)
show rows
var none_here: List[i32] be []
sort_with(none_here, descending)
show none_here
"
    );

    assert_eq!(run(&source), "[[3, 2, 1]]\n[]\n");
}

#[test]
fn test_an_inconsistent_comparison_does_not_crash() {
    let source = "\
define function always_less(a: i32, b: i32) returns i32:
    return 0 - 1

var xs: List[i32] be [5, 3, 9, 1, 7, 2, 8]
sort_with(xs, always_less)
show length(xs)
";

    assert_eq!(run(source), "7\n");
}

#[test]
fn test_a_runtime_error_in_the_comparison_stops_the_sort() {
    let source = "\
define function bad(a: i32, b: i32) returns i32:
    return a / 0

var xs: List[i32] be [1, 2]
sort_with(xs, bad)
";

    assert!(runtime_error(source).contains("zero"));
}

#[test]
fn test_the_key_function_must_fit() {
    let wrong_element =
        format!("{FUNCTIONS}var xs: List[String] be [\"a\"]\nsort_by(xs, double)\n");

    assert_eq!(
        type_errors(&wrong_element),
        vec![SemanticErrorKind::InvalidKeyFunction {
            function: "sort_by",
            element: Type::String,
            found: function(vec![Type::I32], Type::I32)
        }]
    );

    let wrong_result = "\
define function flag(n: i32) returns bool:
    return true

var xs: List[i32] be [1]
sort_by(xs, flag)
";

    assert!(matches!(
        type_errors(wrong_result)[..],
        [SemanticErrorKind::InvalidKeyFunction { .. }]
    ));

    let not_a_function = "var xs: List[i32] be [1]\nsort_by(xs, 3)\n";

    assert!(matches!(
        type_errors(not_a_function)[..],
        [SemanticErrorKind::InvalidKeyFunction { .. }]
    ));
}

#[test]
fn test_the_comparison_function_must_fit() {
    let source = format!("{FUNCTIONS}var xs: List[i32] be [1]\nsort_with(xs, double)\n");

    assert_eq!(
        type_errors(&source),
        vec![SemanticErrorKind::ArgumentTypeMismatch {
            function: "sort_with".to_string(),
            position: 2,
            expected: function(vec![Type::I32, Type::I32], Type::I32),
            found: function(vec![Type::I32], Type::I32)
        }]
    );

    let source = "\
define function smaller(a: i32, b: i32) returns bool:
    return a is less than b

var xs: List[i32] be [1]
sort_with(xs, smaller)
";

    assert!(matches!(
        type_errors(source)[..],
        [SemanticErrorKind::ArgumentTypeMismatch { position: 2, .. }]
    ));
}

#[test]
fn test_sorting_with_a_function_needs_a_var_list() {
    let source = format!("{FUNCTIONS}let xs: List[i32] be [1]\nsort_with(xs, descending)\n");

    assert_eq!(
        type_errors(&source),
        vec![SemanticErrorKind::MutateImmutable {
            function: "sort_with",
            name: "xs".to_string()
        }]
    );

    let source = format!("{FUNCTIONS}let xs: List[i32] be [1]\nsort_by(xs, double)\n");

    assert!(matches!(
        type_errors(&source)[..],
        [SemanticErrorKind::MutateImmutable {
            function: "sort_by",
            ..
        }]
    ));
    assert!(compile(&format!("{FUNCTIONS}show sorted_by([1], double)\n")).is_ok());
}

#[test]
fn test_sorted_with_result_type() {
    assert_eq!(
        type_errors(&format!(
            "{FUNCTIONS}let s: List[String] be sorted_with([1], descending)\n"
        )),
        vec![SemanticErrorKind::TypeMismatch {
            expected: list_of(Type::String),
            found: list_of(Type::I32)
        }]
    );
}

// ----------------------------------------------------------
// sum, min, max
// ----------------------------------------------------------

#[test]
fn test_sum_of_lists_and_arrays() {
    let source = "\
let a: List[i32] be [1, 2, 3]
let b: Array[f32, 2] be [1.5, 2.0]
show sum(a)
show sum(b)
show sum([10, 20])
show sum(ones(2, 2))
let total: i32 be sum(a)
";

    assert_eq!(run(source), "6\n3.5\n30\n4.0\n");
}

#[test]
fn test_sum_overflow_and_empty() {
    assert!(runtime_error("show sum([2147483647, 1])\n").contains("overflow"));
    assert!(runtime_error("let xs: List[i32] be []\nshow sum(xs)\n").contains("empty list"));
}

#[test]
fn test_sum_needs_numbers() {
    assert!(matches!(
        type_errors("show sum([\"a\"])\n")[..],
        [SemanticErrorKind::ExpectedTensor { .. }]
    ));
}

#[test]
fn test_min_and_max() {
    let source = "\
let xs: List[i32] be [4, -2, 9, 0]
show min(xs)
show max(xs)
show min([2.5, 0.5])
show max([\"pear\", \"apple\"])
show min(['b', 'a'])
let empty: List[i32] be []
show min(empty)
show unwrap_or(max(empty), -1)
";

    assert_eq!(
        run(source),
        "some(-2)\nsome(9)\nsome(0.5)\nsome(\"pear\")\nsome('a')\nnone\n-1\n"
    );
}

#[test]
fn test_min_and_max_ignore_nan() {
    assert_eq!(
        run("show max([1.0, 0.0 / 0.0, 3.0])\nshow min([0.0 / 0.0, 2.0])\nshow max([0.0 / 0.0])\n"),
        "some(3.0)\nsome(2.0)\nsome(NaN)\n"
    );
}

#[test]
fn test_min_and_max_work_with_match() {
    let source = "\
define function describe(xs: List[i32]):
    match max(xs):
        case some(top):
            show f\"largest {top}\"
        case none:
            show \"empty\"

describe([3, 8, 1])
describe([])
";

    // `[]` takes its type from the parameter of `describe`.
    assert!(compile(source).is_ok());
    assert_eq!(run(source), "largest 8\nempty\n");
}

#[test]
fn test_min_and_max_need_ordered_elements() {
    assert_eq!(
        type_errors("show max([true, false])\n"),
        vec![SemanticErrorKind::NotSortableElements {
            found: Type::Array(Box::new(Type::Bool), 2)
        }]
    );
    assert!(matches!(
        type_errors("show min(3)\n")[..],
        [SemanticErrorKind::ExpectedKind { .. }]
    ));
}

// ----------------------------------------------------------
// count, unique
// ----------------------------------------------------------

#[test]
fn test_count_in_lists_arrays_and_strings() {
    let source = "\
let xs: List[i32] be [1, 2, 1, 1]
let a: Array[String, 3] be [\"a\", \"b\", \"a\"]
show count(xs, 1)
show count(xs, 5)
show count(a, \"a\")
show count(\"banana\", \"an\")
show count(\"aaaa\", \"aa\")
show count(\"abc\", \"z\")
";

    assert_eq!(run(source), "3\n0\n2\n2\n2\n0\n");
}

#[test]
fn test_count_with_an_empty_text() {
    assert!(runtime_error("show count(\"abc\", \"\")\n").contains("empty"));
}

#[test]
fn test_count_types() {
    assert_eq!(
        type_errors("let xs: List[i32] be [1]\nshow count(xs, \"a\")\n"),
        vec![SemanticErrorKind::ArgumentTypeMismatch {
            function: "count".to_string(),
            position: 2,
            expected: Type::I32,
            found: Type::String
        }]
    );
    assert_eq!(
        type_errors("show count(\"abc\", 1)\n"),
        vec![SemanticErrorKind::ArgumentTypeMismatch {
            function: "count".to_string(),
            position: 2,
            expected: Type::String,
            found: Type::I32
        }]
    );
    assert!(matches!(
        type_errors("show count(5, 1)\n")[..],
        [SemanticErrorKind::ExpectedKind { .. }]
    ));
}

#[test]
fn test_unique_keeps_the_first_of_each() {
    let source = "\
show unique([3, 1, 3, 2, 1])
show unique([\"b\", \"a\", \"b\"])
let lists: List[List[i32]] be [[1], [2], [1]]
show unique(lists)
let empty: List[i32] be []
show unique(empty)
let u: List[i32] be unique([5, 5])
";

    assert_eq!(run(source), "[3, 1, 2]\n[\"b\", \"a\"]\n[[1], [2]]\n[]\n");
}

#[test]
fn test_unique_does_not_change_its_argument() {
    assert_eq!(
        run("var xs: List[i32] be [1, 1]\nlet u be unique(xs)\nappend(xs, 2)\nshow u\nshow xs\n"),
        "[1]\n[1, 1, 2]\n"
    );
}

// ----------------------------------------------------------
// Names
// ----------------------------------------------------------

#[test]
fn test_a_program_may_define_its_own_min_and_max() {
    let source = "\
define function max(a: i32, b: i32) returns i32:
    when a is greater than b:
        return a
    return b

define function count(n: i32) returns i32:
    return n + 1

show max(3, 7)
show count(1)
";

    assert_eq!(run(source), "7\n2\n");
}