// Lambdas, closures, `map`, `filter`, `reduce`, `min_by`, `max_by` and functions that
// return nothing as values.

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

// ----------------------------------------------------------
// Syntax
// ----------------------------------------------------------

#[test]
fn test_parse_lambdas() {
    assert_eq!(
        tree("let f be function(n: i32) -> n * 2\n"),
        "(let f (lambda (n:i32) (* n 2)))"
    );
    assert_eq!(
        tree("let f be function(a, b: i32) -> a + b\n"),
        "(let f (lambda (a b:i32) (+ a b)))"
    );
    assert_eq!(tree("let f be function() -> 1\n"), "(let f (lambda () 1))");
}

#[test]
fn test_the_body_reaches_as_far_as_it_can() {
    assert_eq!(
        tree("show map(xs, function(n) -> n + 1)\n"),
        "(show (call map xs (lambda (n) (+ n 1))))"
    );
    assert_eq!(
        tree("let f be function(n) -> n is greater than 1 and n is less than 5\n"),
        "(let f (lambda (n) (and (gt n 1) (lt n 5))))"
    );
}

#[test]
fn test_a_lambda_can_be_called_right_away_and_nest() {
    assert_eq!(
        tree("show (function(n: i32) -> n)(3)\n"),
        "(show (call (group (lambda (n:i32) n)) 3))"
    );
    assert_eq!(
        tree("let f be function(a) -> function(b) -> a + b\n"),
        "(let f (lambda (a) (lambda (b) (+ a b))))"
    );
}

#[test]
fn test_a_lambda_needs_parentheses_an_arrow_and_a_body() {
    for source in [
        "let f be function n -> n\n",
        "let f be function(n) n\n",
        "let f be function(n) ->\n",
        "let f be function(n: ) -> n\n",
        "let f be function(n -> n\n",
    ] {
        assert_eq!(parse_recovering(source).1.len(), 1, "{source}");
    }
}

// ----------------------------------------------------------
// Types of lambdas
// ----------------------------------------------------------

#[test]
fn test_parameter_types_come_from_the_context() {
    for source in [
        "let f: Function[i32 -> i32] be function(n) -> n + 1\n",
        "let xs: List[i32] be [1]\nshow map(xs, function(n) -> n + 1)\n",
        "define function apply(f: Function[i32 -> i32]) returns i32:\n    return f(1)\n\nshow apply(function(n) -> n)\n",
        "define function make() returns Function[i32 -> i32]:\n    return function(n) -> n\n",
        "let fs: List[Function[i32 -> i32]] be [function(n) -> n, function(n) -> n * 2]\n",
    ] {
        assert!(compile(source).is_ok(), "{source}");
    }
}

#[test]
fn test_a_lambda_without_a_context_needs_its_types() {
    assert_eq!(
        type_errors("let f be function(n) -> n\n"),
        vec![SemanticErrorKind::LambdaParameterNeedsType {
            name: "n".to_string()
        }]
    );
    assert!(compile("let f be function(n: i32) -> n\n").is_ok());
}

#[test]
fn test_the_type_of_a_lambda() {
    assert_eq!(
        type_errors("let f: Function[i32 -> bool] be function(n: i32) -> n + 1\n"),
        vec![SemanticErrorKind::TypeMismatch {
            expected: function(vec![Type::I32], Type::Bool),
            found: function(vec![Type::I32], Type::I32)
        }]
    );
    assert_eq!(
        type_errors("let f: Function[i32, i32 -> i32] be function(n) -> n\n"),
        vec![SemanticErrorKind::TypeMismatch {
            expected: function(vec![Type::I32, Type::I32], Type::I32),
            found: function(vec![Type::I32], Type::I32)
        }]
    );
}

#[test]
fn test_a_wrong_body_is_reported_in_the_body() {
    assert_eq!(
        type_errors("let f: Function[i32 -> i32] be function(n) -> n + \"a\"\n").len(),
        1
    );
}

#[test]
fn test_a_written_type_must_agree_with_the_context() {
    assert_eq!(
        type_errors("let f: Function[i32 -> i32] be function(n: String) -> 1\n"),
        vec![SemanticErrorKind::TypeMismatch {
            expected: function(vec![Type::I32], Type::I32),
            found: function(vec![Type::String], Type::I32)
        }]
    );
}

#[test]
fn test_a_lambda_cannot_be_compared() {
    assert!(matches!(
        type_errors("show (function(n: i32) -> n) is equal to (function(n: i32) -> n)\n")[..],
        [SemanticErrorKind::InvalidOperandType { .. }]
    ));
}

#[test]
fn test_lambda_parameters_must_be_new_names() {
    assert!(compile("let f be function(a: i32, a: i32) -> a\n").is_err());
}

#[test]
fn test_names_in_a_lambda_are_checked() {
    assert!(compile("let f be function(n: i32) -> n + missing\n").is_err());
}

// ----------------------------------------------------------
// Running lambdas
// ----------------------------------------------------------

#[test]
fn test_call_a_lambda() {
    let source = "\
let double: Function[i32 -> i32] be function(n) -> n * 2
let add: Function[i32, i32 -> i32] be function(a, b) -> a + b
let five: Function[-> i32] be function() -> 5
show double(4)
show add(1, 2)
show five()
show (function(n: i32) -> n + 1)(1)
";

    assert_eq!(run(source), "8\n3\n5\n2\n");
}

#[test]
fn test_a_lambda_in_a_list_and_as_a_result() {
    let source = "\
define function adder(k: i32) returns Function[i32 -> i32]:
    return function(n) -> n + k

let fs: List[Function[i32 -> i32]] be [adder(1), adder(10), function(n) -> n * n]

repeat for each f in fs:
    show f(5)
";

    assert_eq!(run(source), "6\n15\n25\n");
}

#[test]
fn test_a_lambda_shows_as_lambda() {
    assert_eq!(run("show function(n: i32) -> n\n"), "<lambda>\n");
}

#[test]
fn test_a_lambda_returning_a_function() {
    let source = "\
let curried: Function[i32 -> Function[i32 -> i32]] be function(a) -> function(b) -> a * b
show curried(6)(7)
";

    assert_eq!(run(source), "42\n");
}

// ----------------------------------------------------------
// Closures
// ----------------------------------------------------------

#[test]
fn test_a_lambda_copies_the_variables_it_uses() {
    let source = "\
var counter be 1
let read: Function[-> i32] be function() -> counter
set counter to 99
show read()
show counter
";

    assert_eq!(run(source), "1\n99\n");
}

#[test]
fn test_a_lambda_sees_constants_and_outer_variables() {
    let source = "\
define LIMIT as 10
let offset be 5
let over: Function[i32 -> bool] be function(n) -> n + offset is greater than LIMIT
show over(4)
show over(6)
";

    assert_eq!(run(source), "false\ntrue\n");
}

#[test]
fn test_a_lambda_inside_a_function_sees_its_parameters_and_locals() {
    let source = "\
define function scaled(xs: List[i32], factor: i32) returns List[i32]:
    let bonus be 1
    return map(xs, function(n) -> n * factor + bonus)

show scaled([1, 2, 3], 10)
";

    assert_eq!(run(source), "[11, 21, 31]\n");
}

#[test]
fn test_a_closure_outlives_the_function_that_made_it() {
    let source = "\
define function adder(k: i32) returns Function[i32 -> i32]:
    return function(n) -> n + k

let add2 be adder(2)
let add7 be adder(7)
show add2(1)
show add7(1)
show add2(10)
";

    assert_eq!(run(source), "3\n8\n12\n");
}

#[test]
fn test_each_pass_of_a_loop_makes_its_own_closure() {
    let source = "\
var fs: List[Function[-> i32]] be []
repeat for each i in 0..3:
    append(fs, function() -> i)
repeat for each f in fs:
    show f()
";

    assert_eq!(run(source), "0\n1\n2\n");
}

#[test]
fn test_a_lambda_copies_a_list_too() {
    let source = "\
var xs: List[i32] be [1, 2]
let total: Function[-> i32] be function() -> sum(xs)
append(xs, 10)
show total()
show sum(xs)
";

    assert_eq!(run(source), "3\n13\n");
}

#[test]
fn test_a_parameter_hides_an_outer_name() {
    let source = "\
let n be 100
let f: Function[i32 -> i32] be function(n) -> n + 1
show f(1)
show n
";

    assert_eq!(run(source), "2\n100\n");
}

#[test]
fn test_the_body_does_not_see_the_callers_variables() {
    let source = "\
define function call_it(f: Function[-> i32]) returns i32:
    let secret be 42
    return f()

let secret be 1
show call_it(function() -> secret)
";

    assert_eq!(run(source), "1\n");
}

#[test]
fn test_a_lambda_can_call_named_functions() {
    let source = "\
define function square(n: i32) returns i32:
    return n * n

show map([1, 2, 3], function(n) -> square(n) + 1)
";

    assert_eq!(run(source), "[2, 5, 10]\n");
}

#[test]
fn test_a_lambda_in_a_text_template() {
    let source = "let inc be function(n: i32) -> n + 1\nshow f\"{inc(1)} {inc(2)}\"\n";

    assert_eq!(run(source), "2 3\n");
}

#[test]
fn test_a_runtime_error_in_a_lambda() {
    assert!(runtime_error("show (function(n: i32) -> 1 / n)(0)\n").contains("zero"));
}

#[test]
fn test_deep_recursion_through_lambdas_is_limited() {
    let source = "\
define function loop_forever(n: i32) returns i32:
    return (function(k: i32) -> loop_forever(k + 1))(n)

show loop_forever(0)
";

    assert!(runtime_error(source).contains("1000"));
}

// ----------------------------------------------------------
// map, filter, reduce
// ----------------------------------------------------------

#[test]
fn test_map() {
    let source = "\
let xs: List[i32] be [1, 2, 3]
let a: Array[i32, 2] be [4, 5]
show map(xs, function(n) -> n * 10)
show map(xs, function(n) -> text(n))
show map(a, function(n) -> n is greater than 4)
let empty: List[i32] be []
show map(empty, function(n) -> n)
";

    assert_eq!(
        run(source),
        "[10, 20, 30]\n[\"1\", \"2\", \"3\"]\n[false, true]\n[]\n"
    );
}

#[test]
fn test_map_result_type() {
    assert!(compile("let s: List[String] be map([1], function(n) -> text(n))\n").is_ok());
    assert_eq!(
        type_errors("let s: List[String] be map([1], function(n) -> n)\n"),
        vec![SemanticErrorKind::TypeMismatch {
            expected: list_of(Type::String),
            found: list_of(Type::I32)
        }]
    );
}

#[test]
fn test_map_with_a_named_function() {
    let source = "\
define function double(n: i32) returns i32:
    return n * 2

show map([1, 2], double)
";

    assert_eq!(run(source), "[2, 4]\n");
}

#[test]
fn test_map_needs_a_function_of_one_element() {
    assert_eq!(
        type_errors("show map([1, 2], 5)\n"),
        vec![SemanticErrorKind::InvalidMappingFunction {
            element: Type::I32,
            found: Type::I32
        }]
    );
    assert!(matches!(
        type_errors("show map([1, 2], function(a: i32, b: i32) -> a)\n")[..],
        [SemanticErrorKind::InvalidMappingFunction { .. }]
    ));
    assert!(matches!(
        type_errors("show map([1, 2], function(s: String) -> s)\n")[..],
        [SemanticErrorKind::InvalidMappingFunction { .. }]
    ));
    assert!(matches!(
        type_errors("show map(5, function(n: i32) -> n)\n")[..],
        [SemanticErrorKind::ExpectedKind { .. }]
    ));
}

#[test]
fn test_filter() {
    let source = "\
let xs: List[i32] be [1, 2, 3, 4, 5]
show filter(xs, function(n) -> n % 2 is equal to 1)
show filter(xs, function(n) -> n is greater than 9)
let words: List[String] be [\"a\", \"bb\", \"ccc\"]
let min_length be 2
show filter(words, function(w) -> length(w) is greater than min_length - 1)
";

    assert_eq!(run(source), "[1, 3, 5]\n[]\n[\"bb\", \"ccc\"]\n");
}

#[test]
fn test_filter_needs_a_predicate() {
    assert_eq!(
        type_errors("show filter([1, 2], function(n) -> n + 1)\n"),
        vec![SemanticErrorKind::ArgumentTypeMismatch {
            function: "filter".to_string(),
            position: 2,
            expected: function(vec![Type::I32], Type::Bool),
            found: function(vec![Type::I32], Type::I32)
        }]
    );
    assert!(matches!(
        type_errors(
            "define function f(n: i32) returns i32:\n    return n\n\nshow filter([1], f)\n"
        )[..],
        [SemanticErrorKind::ArgumentTypeMismatch { position: 2, .. }]
    ));
}

#[test]
fn test_reduce() {
    let source = "\
let xs: List[i32] be [1, 2, 3, 4]
show reduce(xs, 0, function(total, n) -> total + n)
show reduce(xs, 1, function(product, n) -> product * n)
show reduce([\"a\", \"b\", \"c\"], \"\", function(text, w) -> text + w)
let empty: List[i32] be []
show reduce(empty, 7, function(total, n) -> total + n)
show reduce(xs, 0.5, function(total, n) -> total + 1.0)
";

    assert_eq!(run(source), "10\n24\nabc\n7\n4.5\n");
}

#[test]
fn test_reduce_may_build_another_type() {
    let source = "\
let xs: List[i32] be [1, 2, 3]
let label: String be reduce(xs, \"\", function(acc, n) -> acc + text(n) + \",\")
show label
";

    assert_eq!(run(source), "1,2,3,\n");
}

#[test]
fn test_reduce_goes_from_the_left() {
    assert_eq!(
        run("show reduce([1, 2, 3], 100, function(a, n) -> a - n)\n"),
        "94\n"
    );
}

#[test]
fn test_reduce_types() {
    assert!(matches!(
        type_errors("show reduce([1, 2], 0, function(a, n) -> a is equal to n)\n")[..],
        [SemanticErrorKind::ArgumentTypeMismatch { position: 3, .. }]
    ));
    assert!(matches!(
        type_errors("show reduce([1, 2], \"\", function(a: i32, n: i32) -> a)\n")[..],
        [SemanticErrorKind::ArgumentTypeMismatch { position: 3, .. }]
    ));
}

#[test]
fn test_chaining_map_filter_and_reduce() {
    let source = "\
let xs: List[i32] be [1, 2, 3, 4, 5, 6]
let evens be filter(xs, function(n) -> n % 2 is equal to 0)
let squares be map(evens, function(n) -> n * n)
show reduce(squares, 0, function(a, n) -> a + n)
show sum(map(filter(xs, function(n) -> n is greater than 3), function(n) -> n * 2))
";

    assert_eq!(run(source), "56\n30\n");
}

#[test]
fn test_nested_lambdas_in_map() {
    assert_eq!(
        run("show map([1, 2], function(a) -> map([10, 20], function(b) -> a + b))\n"),
        "[[11, 21], [12, 22]]\n"
    );
}

#[test]
fn test_a_runtime_error_in_map_stops_the_program() {
    assert!(runtime_error("show map([1, 0], function(n) -> 10 / n)\n").contains("zero"));
}

#[test]
fn test_the_list_is_not_changed_by_map_and_filter() {
    let source = "\
var xs: List[i32] be [1, 2, 3]
let ys be map(xs, function(n) -> n + 1)
append(xs, 4)
show xs
show ys
";

    assert_eq!(run(source), "[1, 2, 3, 4]\n[2, 3, 4]\n");
}

// ----------------------------------------------------------
// min_by, max_by
// ----------------------------------------------------------

#[test]
fn test_min_by_and_max_by() {
    let source = "\
let words: List[String] be [\"pear\", \"fig\", \"banana\", \"kiwi\"]
show min_by(words, function(w) -> length(w))
show max_by(words, function(w) -> length(w))
show min_by([3, -7, 5], function(n) -> n * n)
show max_by([3, -7, 5], function(n) -> n * n)
";

    assert_eq!(
        run(source),
        "some(\"fig\")\nsome(\"banana\")\nsome(3)\nsome(-7)\n"
    );
}

#[test]
fn test_ties_go_to_the_first() {
    let source = "\
let words: List[String] be [\"bb\", \"aa\", \"c\", \"d\"]
show min_by(words, function(w) -> length(w))
show max_by(words, function(w) -> length(w))
";

    assert_eq!(run(source), "some(\"c\")\nsome(\"bb\")\n");
}

#[test]
fn test_min_by_and_max_by_of_an_empty_list() {
    let source = "\
let empty: List[i32] be []
show min_by(empty, function(n) -> n)
show unwrap_or(max_by(empty, function(n) -> n), -1)
";

    assert_eq!(run(source), "none\n-1\n");
}

#[test]
fn test_nan_keys_do_not_win() {
    let source = "\
define function key(n: i32) returns f32:
    when n is equal to 2:
        return 0.0 / 0.0
    return to_f32(text(n)) + 0.0

show max_by([1, 2, 3], key)
show min_by([1, 2, 3], key)
";

    assert_eq!(run(source), "some(3)\nsome(1)\n");
}

#[test]
fn test_min_by_with_match() {
    let source = "\
let people: List[String] be [\"Ann\", \"Bob\"]

match max_by(people, function(p) -> length(p)):
    case some(person):
        show person
    case none:
        show \"nobody\"
";

    assert_eq!(run(source), "Ann\n");
}

#[test]
fn test_the_key_must_be_sortable() {
    assert!(matches!(
        type_errors("show min_by([1, 2], function(n) -> n is greater than 1)\n")[..],
        [SemanticErrorKind::InvalidKeyFunction {
            function: "min_by",
            ..
        }]
    ));
    assert!(matches!(
        type_errors("show max_by([1, 2], 3)\n")[..],
        [SemanticErrorKind::InvalidKeyFunction {
            function: "max_by",
            ..
        }]
    ));
}

#[test]
fn test_sorting_with_lambdas() {
    let source = "\
var words: List[String] be [\"pear\", \"fig\", \"banana\"]
sort_by(words, function(w) -> length(w))
show words
sort_with(words, function(a, b) -> length(b) - length(a))
show words
show sorted_by([3, 1, 2], function(n) -> 0 - n)
show sorted_with([3, 1, 2], function(a, b) -> a - b)
";

    assert_eq!(
        run(source),
        "[\"fig\", \"pear\", \"banana\"]\n[\"banana\", \"pear\", \"fig\"]\n[3, 2, 1]\n[1, 2, 3]\n"
    );
}

// ----------------------------------------------------------
// Functions that return nothing
// ----------------------------------------------------------

#[test]
fn test_a_function_without_a_result_as_a_value() {
    let source = "\
define function say(n: i32):
    show n

let action: Function[i32 -> nothing] be say
action(1)

define function run_twice(f: Function[i32 -> nothing], n: i32):
    f(n)
    f(n + 1)

run_twice(say, 10)
";

    assert_eq!(run(source), "1\n10\n11\n");
}

#[test]
fn test_a_lambda_that_returns_nothing() {
    let source = "\
define function say(n: i32):
    show n

let action: Function[i32 -> nothing] be function(n) -> say(n * 2)
action(4)
";

    assert_eq!(run(source), "8\n");
}

#[test]
fn test_the_result_of_a_nothing_function_cannot_be_used() {
    let source = "\
define function say(n: i32):
    show n

let action: Function[i32 -> nothing] be say
show action(1)
";

    assert_eq!(type_errors(source), vec![SemanticErrorKind::VoidValue]);
}

#[test]
fn test_nothing_is_only_a_result_type() {
    assert_eq!(
        type_errors("let x: nothing be 1\n"),
        vec![SemanticErrorKind::UnknownType {
            name: "nothing".to_string()
        }]
    );
    assert!(matches!(
        type_errors(
            "define function say(n: i32):\n    show n\n\nlet f: Function[i32 -> i32] be say\n"
        )[..],
        [SemanticErrorKind::TypeMismatch { .. }]
    ));
}