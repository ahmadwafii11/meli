// Lambdas with a block body, named (recursive) lambdas, the rule about captured variables,
// and `for_each`, `any`, `all`, `flat_map` and `zip_with`.

mod common;

use common::{err_kind, tree};
use melilang::driver::{compile, run_source, RunError};
use melilang::parser::{parse, ParseErrorKind};
use melilang::semantic::{analyze, check, SemanticErrorKind, Type};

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

fn name_errors(source: &str) -> Vec<SemanticErrorKind> {
    let program = parse(source).unwrap();

    analyze(&program)
        .unwrap_err()
        .into_iter()
        .map(|error| error.kind)
        .collect()
}

fn type_errors(source: &str) -> Vec<SemanticErrorKind> {
    let program = parse(source).unwrap();

    check(&program)
        .unwrap_err()
        .into_iter()
        .map(|error| error.kind)
        .collect()
}

fn captured(name: &str) -> SemanticErrorKind {
    SemanticErrorKind::CannotChangeCapturedVariable {
        name: name.to_string(),
    }
}

// ----------------------------------------------------------
// Syntax
// ----------------------------------------------------------

#[test]
fn test_parse_a_block_lambda() {
    assert_eq!(
        tree("let f be function(n: i32) returns i32:\n    return n\n"),
        "(let f (lambda (n:i32) -> i32 (block (return n))))"
    );
}

#[test]
fn test_parse_a_block_lambda_without_returns() {
    assert_eq!(
        tree("let f: Function[i32 -> nothing] be function(n):\n    show n\n"),
        "(let f: Function[i32 -> nothing] (lambda (n) (block (show n))))"
    );
}

#[test]
fn test_parse_a_named_lambda() {
    assert_eq!(
        tree("let f be function fact(n: i32) returns i32:\n    return n\n"),
        "(let f (lambda fact (n:i32) -> i32 (block (return n))))"
    );
    assert_eq!(
        tree("let f be function fact(n: i32) -> n\n"),
        "(let f (lambda fact (n:i32) n))"
    );
}

#[test]
fn test_a_block_lambda_can_follow_let_var_set_and_return() {
    let source = "var f be function(n: i32) returns i32:\n    return n\n\nset f to function(n: i32) returns i32:\n    return n + 1\n\ndefine function make() returns Function[i32 -> i32]:\n    return function(n: i32) returns i32:\n        return n * 2\n\nshow f(1)\n";

    assert!(compile(source).is_ok());
    assert_eq!(run(source), "2\n");
}

#[test]
fn test_statements_after_a_block_lambda_still_parse() {
    let source = "let f be function(n: i32) returns i32:\n    return n\nlet g be 5\nshow f(g)\n";

    assert_eq!(run(source), "5\n");
}

#[test]
fn test_a_block_lambda_cannot_be_an_argument() {
    assert_eq!(
        err_kind("show map([1], function(n: i32) returns i32:\n    return n)\n"),
        ParseErrorKind::BlockLambdaNotAllowedHere
    );
    assert_eq!(
        err_kind("show function(n: i32):\n    return n\n"),
        ParseErrorKind::BlockLambdaNotAllowedHere
    );
}

#[test]
fn test_a_block_lambda_in_a_larger_expression_is_an_error() {
    assert_eq!(
        err_kind("let x be 1 + function(n: i32) returns i32:\n    return n\n"),
        ParseErrorKind::BlockLambdaNotAllowedHere
    );
}

#[test]
fn test_the_expression_form_still_works_anywhere() {
    assert_eq!(
        run("show map([1, 2], function(n: i32) -> n + 1)\n"),
        "[2, 3]\n"
    );
}

// ----------------------------------------------------------
// Running block lambdas
// ----------------------------------------------------------

#[test]
fn test_a_block_lambda_with_several_statements() {
    let source = "\
let describe be function(n: i32) returns String:
    var total be 0
    repeat for each i in 0..n:
        set total to total + i
    return f\"sum={total}\"

show describe(5)
show describe(1)
";

    assert_eq!(run(source), "sum=10\nsum=0\n");
}

#[test]
fn test_return_leaves_only_the_lambda() {
    let source = "\
let first_big be function(xs: List[i32]) returns i32:
    repeat for each x in xs:
        when x is greater than 10:
            return x
    return 0

let run be function() returns i32:
    let a be first_big([1, 20, 30])
    let b be first_big([1, 2])
    return a + b

show run()
";

    assert_eq!(run(source), "20\n");
}

#[test]
fn test_break_and_continue_stay_inside_the_lambda() {
    let source = "\
let count_to be function(limit: i32) returns i32:
    var seen be 0
    repeat for each i in 0..100:
        when i is equal to limit:
            break
        when i % 2 is equal to 1:
            continue
        set seen to seen + 1
    return seen

show count_to(10)
";

    assert_eq!(run(source), "5\n");
}

#[test]
fn test_break_outside_a_loop_in_a_lambda_is_an_error() {
    let source = "\
repeat for each i in 0..3:
    let f be function(n: i32) returns i32:
        break
        return n
";

    assert_eq!(
        name_errors(source),
        vec![SemanticErrorKind::BreakOutsideLoop]
    );
}

#[test]
fn test_a_block_lambda_sees_values_around_it() {
    let source = "\
let base be 10
let add be function(n: i32) returns i32:
    return n + base

show add(5)
";

    assert_eq!(run(source), "15\n");
}

#[test]
fn test_a_closure_keeps_the_value_it_copied() {
    let source = "\
var base be 10
let add be function(n: i32) returns i32:
    return n + base

set base to 1000
show add(5)
";

    assert_eq!(run(source), "15\n");
}

#[test]
fn test_a_lambda_can_make_a_lambda() {
    let source = "\
let make be function(step: i32) returns Function[i32 -> i32]:
    return function(n: i32) -> n + step

let add3 be make(3)
show add3(4)
";

    assert_eq!(run(source), "7\n");
}

#[test]
fn test_a_local_variable_can_be_changed_in_a_nested_block() {
    let source = "\
let f be function(n: i32) returns i32:
    var total be 0
    when n is greater than 0:
        set total to total + n
    otherwise:
        set total to 99
    return total

show f(4)
show f(0)
";

    assert_eq!(run(source), "4\n99\n");
}

#[test]
fn test_a_block_lambda_may_use_match() {
    let source = "\
let unwrap_or_zero be function(o: Option[i32]) returns i32:
    match o:
        case some(x):
            return x
        case none:
            return 0

show unwrap_or_zero(some(7))
show unwrap_or_zero(none())
";

    assert_eq!(run(source), "7\n0\n");
}

#[test]
fn test_a_block_lambda_returning_nothing() {
    let source = "\
let hello be function(name: String):
    show f\"hello {name}\"

hello(\"mel\")
";

    assert_eq!(run(source), "hello mel\n");
}

#[test]
fn test_parameter_types_can_come_from_the_let() {
    let source = "\
let double: Function[i32 -> i32] be function(n):
    return n * 2

show double(21)
";

    assert_eq!(run(source), "42\n");
}

#[test]
fn test_a_block_lambda_without_a_context_needs_parameter_types() {
    assert_eq!(
        type_errors("let f be function(n):\n    show n\n"),
        vec![SemanticErrorKind::LambdaParameterNeedsType {
            name: "n".to_string()
        }]
    );
}

#[test]
fn test_a_block_lambda_can_be_passed_after_a_let() {
    let source = "\
let square be function(n: i32) returns i32:
    let result be n * n
    return result

show map([1, 2, 3], square)
";

    assert_eq!(run(source), "[1, 4, 9]\n");
}

// ----------------------------------------------------------
// Types of block lambdas
// ----------------------------------------------------------

#[test]
fn test_the_return_type_is_checked() {
    let errors = type_errors("let f be function(n: i32) returns i32:\n    return \"x\"\n");

    assert_eq!(
        errors,
        vec![SemanticErrorKind::ReturnTypeMismatch {
            expected: Type::I32,
            found: Type::String
        }]
    );
}

#[test]
fn test_a_missing_return_value_is_an_error() {
    assert_eq!(
        type_errors("let f be function(n: i32) returns i32:\n    return\n"),
        vec![SemanticErrorKind::MissingReturnValue {
            expected: Type::I32
        }]
    );
}

#[test]
fn test_returns_left_out_means_nothing() {
    assert_eq!(
        type_errors("let f be function(n: i32):\n    return n\n"),
        vec![SemanticErrorKind::ReturnValueInVoidFunction]
    );
}

#[test]
fn test_the_type_of_a_block_lambda() {
    assert!(compile(
        "let f: Function[i32 -> i32] be function(n: i32) returns i32:\n    return n\n"
    )
    .is_ok());

    assert_eq!(
        type_errors(
            "let f: Function[i32 -> bool] be function(n: i32) returns i32:\n    return n\n"
        ),
        vec![SemanticErrorKind::TypeMismatch {
            expected: Type::Function(vec![Type::I32], Box::new(Type::Bool)),
            found: Type::Function(vec![Type::I32], Box::new(Type::I32)),
        }]
    );
}

#[test]
fn test_a_return_in_the_lambda_does_not_use_the_outer_function_type() {
    let source = "\
define function outer() returns String:
    let inner be function(n: i32) returns i32:
        return n
    return \"ok\"

show outer()
";

    assert_eq!(run(source), "ok\n");
}

// ----------------------------------------------------------
// Captured variables are read-only
// ----------------------------------------------------------

#[test]
fn test_set_on_a_captured_variable_is_an_error() {
    let source = "\
var base be 10
let f be function(n: i32) returns i32:
    set base to 3
    return n
";

    assert_eq!(name_errors(source), vec![captured("base")]);
}

#[test]
fn test_append_to_a_captured_list_is_an_error() {
    let source = "\
var xs: List[i32] be []
let f be function(n: i32):
    append(xs, n)
";

    assert_eq!(name_errors(source), vec![captured("xs")]);
}

#[test]
fn test_other_mutations_of_a_captured_list_are_errors() {
    for call in ["sort(xs)", "reverse(xs)", "pop(xs)", "extend(xs, [1])"] {
        let source = format!("var xs: List[i32] be [1]\nlet f be function(n: i32):\n    {call}\n");

        assert_eq!(name_errors(&source), vec![captured("xs")], "{call}");
    }
}

#[test]
fn test_set_on_an_element_of_a_captured_array_is_an_error() {
    let source = "\
var grid: Array[i32, 2] be [1, 2]
let f be function(n: i32):
    set grid[0] to n
";

    assert_eq!(name_errors(source), vec![captured("grid")]);
}

#[test]
fn test_an_expression_lambda_cannot_change_a_captured_variable_either() {
    let source = "\
var xs: List[i32] be []
let f be function(n: i32) -> append(xs, n)
";

    assert_eq!(name_errors(source), vec![captured("xs")]);
}

#[test]
fn test_a_nested_lambda_cannot_change_the_variable_of_the_lambda_around_it() {
    let source = "\
let outer be function(n: i32):
    var total be 0
    let inner be function(m: i32):
        set total to m
";

    assert_eq!(name_errors(source), vec![captured("total")]);
}

#[test]
fn test_a_lambda_can_change_its_own_variables() {
    let source = "\
let f be function(n: i32) returns List[i32]:
    var xs: List[i32] be []
    repeat for each i in 0..n:
        append(xs, i)
    sort(xs)
    return xs

show f(3)
";

    assert_eq!(run(source), "[0, 1, 2]\n");
}

#[test]
fn test_a_function_inside_a_function_can_still_change_its_own_variables() {
    let source = "\
define function total(n: i32) returns i32:
    var sum be 0
    repeat for each i in 0..n:
        set sum to sum + i
    return sum

let f be function(n: i32) returns i32:
    return total(n)

show f(4)
";

    assert_eq!(run(source), "6\n");
}

#[test]
fn test_a_captured_immutable_variable_is_still_an_immutable_error() {
    let source = "\
let base be 1
let f be function(n: i32) returns i32:
    set base to 3
    return n
";

    assert_eq!(
        name_errors(source),
        vec![SemanticErrorKind::AssignToImmutable {
            name: "base".to_string()
        }]
    );
}

// ----------------------------------------------------------
// Recursive lambdas
// ----------------------------------------------------------

#[test]
fn test_a_lambda_can_call_itself() {
    let source = "\
let fact be function fact(n: i32) returns i32:
    when n is less than 2:
        return 1
    return n * fact(n - 1)

show fact(5)
show fact(10)
";

    assert_eq!(run(source), "120\n3628800\n");
}

#[test]
fn test_the_inner_name_may_differ_from_the_variable() {
    let source = "\
let f be function again(n: i32) returns i32:
    when n is equal to 0:
        return 0
    return n + again(n - 1)

show f(4)
";

    assert_eq!(run(source), "10\n");
}

#[test]
fn test_a_named_lambda_can_be_passed_around() {
    let source = "\
let fib be function fib(n: i32) returns i32:
    when n is less than 2:
        return n
    return fib(n - 1) + fib(n - 2)

show map([0, 1, 2, 3, 4, 5, 6], fib)
";

    assert_eq!(run(source), "[0, 1, 1, 2, 3, 5, 8]\n");
}

#[test]
fn test_the_name_of_a_lambda_is_not_visible_outside() {
    let source = "let f be function g(n: i32) returns i32:\n    return n\n\nshow g(1)\n";

    assert_eq!(
        name_errors(source),
        vec![SemanticErrorKind::UndefinedName {
            name: "g".to_string()
        }]
    );
}

#[test]
fn test_a_parameter_hides_the_name_of_the_lambda() {
    let source = "\
let f be function n(n: i32) returns i32:
    return n

show f(3)
";

    assert_eq!(run(source), "3\n");
}

#[test]
fn test_a_recursive_lambda_that_never_stops_hits_the_depth_limit() {
    let message = runtime_error(
        "let loop_forever be function again(n: i32) returns i32:\n    return again(n + 1)\n\nshow loop_forever(0)\n",
    );

    assert!(message.contains("1000"), "{message}");
}

#[test]
fn test_a_recursive_lambda_with_the_wrong_argument_count() {
    let source = "let f be function g(n: i32) returns i32:\n    return g(n, n)\n";

    assert_eq!(
        name_errors(source),
        vec![SemanticErrorKind::WrongArgumentCount {
            name: "g".to_string(),
            expected: 1,
            found: 2
        }]
    );
}

#[test]
fn test_a_recursive_lambda_result_is_type_checked() {
    let source = "let f be function g(n: i32) returns i32:\n    return g(n) + \"x\"\n";

    assert!(!type_errors(source).is_empty());
}

#[test]
fn test_an_expression_lambda_may_be_named() {
    assert_eq!(
        run("let f be function twice(n: i32) -> n * 2\nshow f(4)\n"),
        "8\n"
    );
}

// ----------------------------------------------------------
// Showing lambdas
// ----------------------------------------------------------

#[test]
fn test_show_a_lambda() {
    assert_eq!(
        run("let f be function(n: i32) -> n\nshow f\n"),
        "<lambda>\n"
    );
    assert_eq!(
        run("let f be function fact(n: i32) -> n\nshow f\n"),
        "<lambda fact>\n"
    );
}

// ----------------------------------------------------------
// for_each
// ----------------------------------------------------------

#[test]
fn test_for_each_with_a_named_function() {
    let source = "\
define function say(n: i32):
    show n * 10

for_each([1, 2, 3], say)
";

    assert_eq!(run(source), "10\n20\n30\n");
}

#[test]
fn test_for_each_with_a_block_lambda() {
    let source = "\
let print_pair be function(n: i32):
    show n
    show n * n

for_each([2, 3], print_pair)
";

    assert_eq!(run(source), "2\n4\n3\n9\n");
}

#[test]
fn test_for_each_on_an_array_and_an_empty_list() {
    let source = "\
define function say(n: i32):
    show n

let empty: List[i32] be []

for_each([7, 8], say)
for_each(empty, say)
";

    assert_eq!(run(source), "7\n8\n");
}

#[test]
fn test_for_each_is_a_statement_not_a_value() {
    assert_eq!(
        type_errors("define function say(n: i32):\n    show n\n\nlet x be for_each([1], say)\n"),
        vec![SemanticErrorKind::VoidValue]
    );
}

#[test]
fn test_for_each_needs_a_function_that_returns_nothing() {
    let errors = type_errors("for_each([1, 2], function(n: i32) -> n + 1)\n");

    assert!(matches!(
        errors.as_slice(),
        [SemanticErrorKind::ArgumentTypeMismatch { function, position: 2, .. }] if function == "for_each"
    ));
}

#[test]
fn test_for_each_stops_at_the_first_runtime_error() {
    let source = "\
define function risky(n: i32):
    show 10 / n

for_each([5, 0, 2], risky)
";
    let mut output = Vec::new();

    assert!(matches!(
        run_source(source, &mut output),
        Err(RunError::Runtime(_))
    ));
    assert_eq!(String::from_utf8(output).unwrap(), "2\n");
}

// ----------------------------------------------------------
// any and all
// ----------------------------------------------------------

#[test]
fn test_any_and_all() {
    let source = "\
let xs be [1, 2, 3, 4]
show any(xs, function(n) -> n is greater than 3)
show any(xs, function(n) -> n is greater than 4)
show all(xs, function(n) -> n is greater than 0)
show all(xs, function(n) -> n is greater than 1)
";

    assert_eq!(run(source), "true\nfalse\ntrue\nfalse\n");
}

#[test]
fn test_any_and_all_of_an_empty_list() {
    let source = "\
let empty: List[i32] be []
show any(empty, function(n) -> true)
show all(empty, function(n) -> false)
";

    assert_eq!(run(source), "false\ntrue\n");
}

#[test]
fn test_any_stops_at_the_first_true_and_all_at_the_first_false() {
    let source = "\
define function seen(n: i32) returns bool:
    show n
    return n is greater than 1

show any([1, 2, 3, 4], seen)
show all([5, 0, 6, 7], function(n) -> seen(n))
";

    assert_eq!(run(source), "1\n2\ntrue\n5\n0\nfalse\n");
}

#[test]
fn test_any_and_all_need_a_predicate() {
    for name in ["any", "all"] {
        let errors = type_errors(&format!("show {name}([1, 2], function(n) -> n + 1)\n"));

        assert!(
            matches!(
                errors.as_slice(),
                [SemanticErrorKind::ArgumentTypeMismatch { function, position: 2, .. }] if function == name
            ),
            "{name}: {errors:?}"
        );
    }
}

#[test]
fn test_any_and_all_give_a_bool() {
    assert!(compile("let b: bool be any([1], function(n) -> true)\n").is_ok());
    assert!(compile("let b: bool be all([1], function(n) -> true)\n").is_ok());
    assert!(!type_errors("let b: i32 be any([1], function(n) -> true)\n").is_empty());
}

#[test]
fn test_any_on_a_list_of_strings() {
    let source = "\
let words be [\"a\", \"bb\", \"ccc\"]
show any(words, function(w) -> length(w) is equal to 2)
";

    assert_eq!(run(source), "true\n");
}

// ----------------------------------------------------------
// flat_map
// ----------------------------------------------------------

#[test]
fn test_flat_map() {
    assert_eq!(
        run("show flat_map([1, 2, 3], function(n) -> [n, n * n])\n"),
        "[1, 1, 2, 4, 3, 9]\n"
    );
}

#[test]
fn test_flat_map_with_empty_results() {
    let source = "\
let xs: List[i32] be [1, 2, 3, 4]
show flat_map(xs, function(n: i32) -> filter(xs, function(m) -> m is equal to n * 2))
";

    assert_eq!(run(source), "[2, 4]\n");
}

#[test]
fn test_flat_map_of_an_empty_list() {
    let source = "\
let empty: List[i32] be []
show length(flat_map(empty, function(n) -> [n]))
";

    assert_eq!(run(source), "0\n");
}

#[test]
fn test_flat_map_gives_a_list() {
    assert!(
        compile("let xs: List[i32] be flat_map([1, 2], function(n) -> [n, n])\nshow xs\n").is_ok()
    );
    assert!(!type_errors("let xs: List[String] be flat_map([1], function(n) -> [n])\n").is_empty());
}

#[test]
fn test_flat_map_needs_a_function_that_returns_a_list() {
    let errors = type_errors("show flat_map([1, 2], function(n) -> n)\n");

    assert!(
        matches!(
            errors.as_slice(),
            [SemanticErrorKind::InvalidFlatMapFunction { .. }]
        ),
        "{errors:?}"
    );
}

#[test]
fn test_flat_map_needs_a_list_first() {
    let errors = type_errors("show flat_map(5, function(n) -> [n])\n");

    assert!(matches!(
        errors.first(),
        Some(SemanticErrorKind::ExpectedKind { .. })
    ));
}

#[test]
fn test_flat_map_has_a_size_limit() {
    let source = "\
var big: List[i32] be [0]
repeat for each i in 0..23:
    extend(big, big)

show length(flat_map(big, function(n) -> big))
";

    assert!(runtime_error(source).contains("more than"));
}

// ----------------------------------------------------------
// zip_with
// ----------------------------------------------------------

#[test]
fn test_zip_with() {
    assert_eq!(
        run("show zip_with([1, 2, 3], [10, 20, 30], function(a, b) -> a + b)\n"),
        "[11, 22, 33]\n"
    );
}

#[test]
fn test_zip_with_different_types() {
    let source = "\
let names be [\"a\", \"b\"]
let ages be [30, 40]
show zip_with(names, ages, function(name, age) -> f\"{name}={age}\")
";

    assert_eq!(run(source), "[\"a=30\", \"b=40\"]\n");
}

#[test]
fn test_zip_with_a_block_lambda() {
    let source = "\
let bigger be function(a: i32, b: i32) returns i32:
    when a is greater than b:
        return a
    return b

show zip_with([1, 9, 3], [4, 5, 6], bigger)
";

    assert_eq!(run(source), "[4, 9, 6]\n");
}

#[test]
fn test_zip_with_empty_lists() {
    let source = "\
let a: List[i32] be []
let b: List[i32] be []
show length(zip_with(a, b, function(x, y) -> x + y))
";

    assert_eq!(run(source), "0\n");
}

#[test]
fn test_zip_with_lists_of_different_length_is_a_runtime_error() {
    let message = runtime_error("show zip_with([1, 2, 3], [1], function(a, b) -> a + b)\n");

    assert!(message.contains("3 and 1"), "{message}");
}

#[test]
fn test_zip_with_gives_a_list_of_the_result_type() {
    assert!(compile(
        "let xs: List[bool] be zip_with([1], [2], function(a, b) -> a is less than b)\n"
    )
    .is_ok());
}

#[test]
fn test_zip_with_needs_a_function_of_two_items() {
    let errors = type_errors("show zip_with([1], [2], function(a) -> a)\n");

    assert!(
        matches!(
            errors.as_slice(),
            [SemanticErrorKind::InvalidZipFunction { .. }]
        ),
        "{errors:?}"
    );

    let errors = type_errors("show zip_with([1], [\"a\"], function(a: i32, b: i32) -> a)\n");

    assert!(
        matches!(
            errors.as_slice(),
            [SemanticErrorKind::InvalidZipFunction { .. }]
        ),
        "{errors:?}"
    );
}

#[test]
fn test_zip_with_needs_lists() {
    let errors = type_errors("show zip_with(1, [2], function(a, b) -> a)\n");

    assert!(matches!(
        errors.first(),
        Some(SemanticErrorKind::ExpectedKind { .. })
    ));
}

#[test]
fn test_wrong_argument_counts() {
    for source in [
        "for_each([1])\n",
        "show any([1])\n",
        "show all([1])\n",
        "show flat_map([1])\n",
        "show zip_with([1], [2])\n",
    ] {
        assert!(
            matches!(
                name_errors(source).as_slice(),
                [SemanticErrorKind::WrongArgumentCount { .. }]
            ),
            "{source}"
        );
    }
}

#[test]
fn test_the_new_names_can_be_hidden_by_the_program() {
    let source = "\
define function any(n: i32) returns i32:
    return n + 1

show any(1)
";

    assert_eq!(run(source), "2\n");
}

#[test]
fn test_the_new_builtins_are_not_values() {
    assert!(compile("let f be any\n").is_err());
}