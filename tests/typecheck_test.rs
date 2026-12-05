use melilang::parser::parse;
use melilang::semantic::{check, check_types, SemanticError, SemanticErrorKind, Type};

fn run_types(source: &str) -> Result<(), Vec<SemanticError>> {
    let program = parse(source).unwrap_or_else(|e| panic!("parse failed for {source:?}: {e}"));

    check_types(&program)
}

fn ok(source: &str) {
    if let Err(errors) = run_types(source) {
        panic!("expected no type errors for {source:?}, got {errors:?}");
    }
}

fn kinds(source: &str) -> Vec<SemanticErrorKind> {
    match run_types(source) {
        Ok(()) => panic!("expected type errors for {source:?}"),
        Err(errors) => errors.into_iter().map(|e| e.kind).collect(),
    }
}

fn mismatch(expected: Type, found: Type) -> SemanticErrorKind {
    SemanticErrorKind::TypeMismatch { expected, found }
}

fn mismatched(operator: &'static str, left: Type, right: Type) -> SemanticErrorKind {
    SemanticErrorKind::MismatchedOperands {
        operator,
        left,
        right,
    }
}

fn invalid(operator: &'static str, found: Type) -> SemanticErrorKind {
    SemanticErrorKind::InvalidOperandType { operator, found }
}

const ADD: &str = "define function add(a: i32, b: i32) returns i32:\n    return a + b\n";

// ----------------------------------------------------------
// Literals, inference, and annotations
// ----------------------------------------------------------

#[test]
fn test_inferred_literal_types() {
    ok("let a be 1\nlet b be 1.5\nlet c be true\nlet d be \"s\"\nlet e be 'c'\n");
    ok("let a: i32 be 1\nlet b: f32 be 1.5\nlet c: bool be true\nlet d: String be \"s\"\nlet e: char be 'c'\n");
}

#[test]
fn test_inferred_type_is_used_later() {
    ok("let a be 1\nlet b: i32 be a\n");
    assert_eq!(
        kinds("let a be 1\nlet b: f32 be a\n"),
        vec![mismatch(Type::F32, Type::I32)]
    );
}

#[test]
fn test_annotation_mismatches() {
    assert_eq!(
        kinds("let x: i32 be 1.5\n"),
        vec![mismatch(Type::I32, Type::F32)]
    );
    assert_eq!(
        kinds("let x: f32 be 1\n"),
        vec![mismatch(Type::F32, Type::I32)]
    );
    assert_eq!(
        kinds("let x: bool be 1\n"),
        vec![mismatch(Type::Bool, Type::I32)]
    );
    assert_eq!(
        kinds("let x: String be 'a'\n"),
        vec![mismatch(Type::String, Type::Char)]
    );
    assert_eq!(
        kinds("let x: char be \"a\"\n"),
        vec![mismatch(Type::Char, Type::String)]
    );
}

#[test]
fn test_unknown_type_name() {
    assert_eq!(
        kinds("let x: Foo be 1\n"),
        vec![SemanticErrorKind::UnknownType {
            name: "Foo".to_string()
        }]
    );
    // Type names are case sensitive.
    assert!(matches!(
        kinds("let x: string be \"a\"\n")[..],
        [SemanticErrorKind::UnknownType { .. }]
    ));
}

#[test]
fn test_generic_types_are_not_supported_yet() {
    assert_eq!(
        kinds("let x: Array[f32, 3] be 1\n"),
        vec![SemanticErrorKind::UnsupportedType {
            name: "Array".to_string()
        }]
    );
    assert!(matches!(
        kinds("define function f(x: Tensor[f32, 3]):\n    show 1\n")[..],
        [SemanticErrorKind::UnsupportedType { .. }]
    ));
}

#[test]
fn test_constants_take_the_type_of_their_value() {
    ok("define N as 10\nlet x: i32 be N\n");
    assert_eq!(
        kinds("define N as 10\nlet x: f32 be N\n"),
        vec![mismatch(Type::F32, Type::I32)]
    );
}

#[test]
fn test_integer_literal_range() {
    ok("let x be 2147483647\n");
    ok("let x be -2147483648\n");
    assert_eq!(
        kinds("let x be 2147483648\n"),
        vec![SemanticErrorKind::IntegerLiteralOutOfRange]
    );
    assert_eq!(
        kinds("let x be -2147483649\n"),
        vec![SemanticErrorKind::IntegerLiteralOutOfRange]
    );
}

#[test]
fn test_float_literal_range() {
    ok("let x be 3.4e38\n");
    assert_eq!(
        kinds("let x be 1e39\n"),
        vec![SemanticErrorKind::FloatLiteralOutOfRange]
    );
}

// ----------------------------------------------------------
// Operators
// ----------------------------------------------------------

#[test]
fn test_arithmetic_on_matching_numeric_types() {
    ok("let a: i32 be 1 + 2 * 3 - 4 / 2 % 3\n");
    ok("let b: f32 be 1.0 + 2.5 * 3.0 - 4.0 / 2.0\n");
}

#[test]
fn test_integer_division_is_an_integer() {
    ok("let q: i32 be 10 / 4\n");
    assert_eq!(
        kinds("let q: f32 be 10 / 4\n"),
        vec![mismatch(Type::F32, Type::I32)]
    );
}

#[test]
fn test_no_implicit_conversion_in_arithmetic() {
    assert_eq!(
        kinds("let x be 1 + 1.0\n"),
        vec![mismatched("+", Type::I32, Type::F32)]
    );
    assert_eq!(
        kinds("let x be 2.0 * 3\n"),
        vec![mismatched("*", Type::F32, Type::I32)]
    );
}

#[test]
fn test_arithmetic_on_non_numbers() {
    assert_eq!(
        kinds("let x be true + false\n"),
        vec![invalid("+", Type::Bool)]
    );
    assert_eq!(
        kinds("let x be \"a\" + \"b\"\n"),
        vec![invalid("+", Type::String)]
    );
    assert_eq!(
        kinds("let x be 'a' - 'b'\n"),
        vec![invalid("-", Type::Char)]
    );
    assert_eq!(
        kinds("let x be 1 + true\n"),
        vec![mismatched("+", Type::I32, Type::Bool)]
    );
}

#[test]
fn test_unary_operators() {
    ok("let a be -1\nlet b be -1.5\nlet c be not true\nlet d be - -2\n");
    assert_eq!(kinds("let x be -true\n"), vec![invalid("-", Type::Bool)]);
    assert_eq!(kinds("let x be -\"a\"\n"), vec![invalid("-", Type::String)]);
    assert_eq!(kinds("let x be not 1\n"), vec![invalid("not", Type::I32)]);
}

#[test]
fn test_comparisons_produce_bool() {
    ok("let a: bool be 1 is less than 2\nlet b: bool be 1.5 is at least 0.5\nlet c: bool be 'a' is at most 'z'\n");
    ok("let a be \"x\" is equal to \"y\"\nlet b be true is not equal to false\nlet c be 'a' is equal to 'b'\n");
}

#[test]
fn test_comparison_operand_types_must_match() {
    assert_eq!(
        kinds("let x be 1 is less than 2.0\n"),
        vec![mismatched("is less than", Type::I32, Type::F32)]
    );
    assert_eq!(
        kinds("let x be 1 is equal to \"1\"\n"),
        vec![mismatched("is equal to", Type::I32, Type::String)]
    );
}

#[test]
fn test_ordering_is_only_for_numbers_and_chars() {
    assert_eq!(
        kinds("let x be \"a\" is less than \"b\"\n"),
        vec![invalid("is less than", Type::String)]
    );
    assert_eq!(
        kinds("let x be true is greater than false\n"),
        vec![invalid("is greater than", Type::Bool)]
    );
}

#[test]
fn test_logical_operators() {
    ok("let a be true and false or true\nlet b be 1 is equal to 1 and 2 is less than 3\n");
    assert_eq!(
        kinds("let x be 1 and true\n"),
        vec![mismatched("and", Type::I32, Type::Bool)]
    );
    assert_eq!(kinds("let x be 1 or 2\n"), vec![invalid("or", Type::I32)]);
}

#[test]
fn test_matrix_multiply_is_not_supported_yet() {
    assert!(matches!(
        kinds("let x be 1 @ 2\n")[..],
        [SemanticErrorKind::UnsupportedFeature { .. }]
    ));
}

#[test]
fn test_grouping_keeps_the_type() {
    ok("let x: i32 be (1 + 2) * 3\nlet y: bool be (1 is less than 2)\n");
}

// ----------------------------------------------------------
// Conditions, ranges, and loops
// ----------------------------------------------------------

#[test]
fn test_conditions_must_be_bool() {
    ok("when 1 is equal to 1:\n    show 1\nrepeat while true:\n    show 1\n");
    assert_eq!(
        kinds("when 1:\n    show 1\n"),
        vec![SemanticErrorKind::ConditionNotBool { found: Type::I32 }]
    );
    assert_eq!(
        kinds("repeat while \"yes\":\n    show 1\n"),
        vec![SemanticErrorKind::ConditionNotBool {
            found: Type::String
        }]
    );
    assert_eq!(
        kinds("when true:\n    show 1\notherwise when 0:\n    show 2\n"),
        vec![SemanticErrorKind::ConditionNotBool { found: Type::I32 }]
    );
}

#[test]
fn test_loop_variable_is_i32() {
    ok("repeat for each i in 0..10:\n    let k: i32 be i\n");
    assert_eq!(
        kinds("repeat for each i in 0..10:\n    let k: f32 be i\n"),
        vec![mismatch(Type::F32, Type::I32)]
    );
}

#[test]
fn test_range_bounds_must_be_integers() {
    assert_eq!(
        kinds("let r be 0.0..1.0\n"),
        vec![
            SemanticErrorKind::RangeBoundNotInteger { found: Type::F32 },
            SemanticErrorKind::RangeBoundNotInteger { found: Type::F32 },
        ]
    );
    ok("let n be 5\nlet r be 0..n + 1\n");
}

#[test]
fn test_range_can_be_stored_and_iterated() {
    ok("let r be 0..3\nrepeat for each i in r:\n    show i\n");
}

#[test]
fn test_only_ranges_can_be_iterated() {
    assert_eq!(
        kinds("repeat for each i in 5:\n    show i\n"),
        vec![SemanticErrorKind::NotIterable { found: Type::I32 }]
    );
}

#[test]
fn test_loop_body_is_still_checked_after_a_bad_iterable() {
    let errors = kinds("repeat for each i in 5:\n    let x: bool be i\n");

    // `i` has no known type, so the body adds no second error.
    assert_eq!(errors.len(), 1);
}

// ----------------------------------------------------------
// Assignment
// ----------------------------------------------------------

#[test]
fn test_assignment_types() {
    ok("var x be 1\nset x to 2\nset x to x + 1\n");
    assert_eq!(
        kinds("var x be 1\nset x to 2.0\n"),
        vec![mismatch(Type::I32, Type::F32)]
    );
    assert_eq!(
        kinds("var s: String be \"a\"\nset s to 'b'\n"),
        vec![mismatch(Type::String, Type::Char)]
    );
}

// ----------------------------------------------------------
// Functions
// ----------------------------------------------------------

#[test]
fn test_function_with_matching_types() {
    ok(&format!("{ADD}let r: i32 be add(1, 2)\nshow add(r, 3)\n"));
}

#[test]
fn test_call_result_type() {
    assert_eq!(
        kinds(&format!("{ADD}let r: f32 be add(1, 2)\n")),
        vec![mismatch(Type::F32, Type::I32)]
    );
}

#[test]
fn test_argument_type_mismatch() {
    assert_eq!(
        kinds(&format!("{ADD}show add(1, 2.0)\n")),
        vec![SemanticErrorKind::ArgumentTypeMismatch {
            function: "add".to_string(),
            position: 2,
            expected: Type::I32,
            found: Type::F32,
        }]
    );
}

#[test]
fn test_every_wrong_argument_is_reported() {
    let errors = kinds(&format!("{ADD}show add(true, \"x\")\n"));

    assert_eq!(errors.len(), 2);
}

#[test]
fn test_return_type_mismatch() {
    assert_eq!(
        kinds("define function f() returns f32:\n    return 1\n"),
        vec![SemanticErrorKind::ReturnTypeMismatch {
            expected: Type::F32,
            found: Type::I32
        }]
    );
    assert_eq!(
        kinds("define function f() returns i32:\n    return true\n"),
        vec![SemanticErrorKind::ReturnTypeMismatch {
            expected: Type::I32,
            found: Type::Bool
        }]
    );
}

#[test]
fn test_return_without_value_needs_no_returns_type() {
    ok("define function f():\n    show 1\n    return\n");
    assert_eq!(
        kinds("define function f() returns i32:\n    return\n"),
        vec![SemanticErrorKind::MissingReturnValue {
            expected: Type::I32
        }]
    );
}

#[test]
fn test_function_without_returns_cannot_return_a_value() {
    assert_eq!(
        kinds("define function f():\n    return 1\n"),
        vec![SemanticErrorKind::ReturnValueInVoidFunction]
    );
}

#[test]
fn test_calls_that_return_nothing() {
    let void = "define function say():\n    show 1\n";

    ok(&format!("{void}say()\n"));
    assert_eq!(
        kinds(&format!("{void}let x be say()\n")),
        vec![SemanticErrorKind::VoidValue]
    );
    assert_eq!(
        kinds(&format!("{void}show say()\n")),
        vec![SemanticErrorKind::VoidValue]
    );
    // One error, not a second one for the addition.
    assert_eq!(
        kinds(&format!("{void}let x be say() + 1\n")),
        vec![SemanticErrorKind::VoidValue]
    );
}

#[test]
fn test_function_used_before_its_definition() {
    ok("let x: i32 be f()\ndefine function f() returns i32:\n    return 1\n");
}

#[test]
fn test_recursion_is_typed() {
    ok("define function f(n: i32) returns i32:\n    when n is at most 0:\n        return 0\n    return f(n - 1)\n");
}

#[test]
fn test_unknown_types_in_signatures_are_reported_once() {
    assert_eq!(
        kinds("define function f(a: Foo) returns Bar:\n    return a\n").len(),
        2
    );
}

#[test]
fn test_parameters_are_typed_inside_the_body() {
    assert_eq!(
        kinds("define function f(a: i32) returns bool:\n    return a\n"),
        vec![SemanticErrorKind::ReturnTypeMismatch {
            expected: Type::Bool,
            found: Type::I32
        }]
    );
}

#[test]
fn test_nested_function_restores_the_outer_return_type() {
    ok("\
define function outer() returns i32:
    define function inner() returns bool:
        return true
    return 1
");
}

#[test]
fn test_function_is_not_a_value() {
    assert_eq!(
        kinds("define function f() returns i32:\n    return 1\nlet g be f\n"),
        vec![SemanticErrorKind::NotAValue {
            name: "f".to_string()
        }]
    );
}

#[test]
fn test_calling_a_non_function() {
    assert_eq!(
        kinds("let x be 1\nshow x(2)\n"),
        vec![SemanticErrorKind::ExpressionNotCallable { found: Type::I32 }]
    );
    assert_eq!(
        kinds("define function f() returns i32:\n    return 1\nshow f()(2)\n"),
        vec![SemanticErrorKind::ExpressionNotCallable { found: Type::I32 }]
    );
}

#[test]
fn test_the_spec_example_with_f32_parameters() {
    let function = "\
define function calculate_accuracy(correct: f32, total: f32) returns f32:
    return correct / total
";

    ok(&format!("{function}show calculate_accuracy(90.0, 100.0)\n"));
    assert_eq!(
        kinds(&format!("{function}show calculate_accuracy(90, 100)\n")).len(),
        2
    );
}

// ----------------------------------------------------------
// Unsupported features
// ----------------------------------------------------------

#[test]
fn test_array_values_are_not_supported_yet() {
    assert!(matches!(
        kinds("let a be [1, 2, 3]\n")[..],
        [SemanticErrorKind::UnsupportedFeature { .. }]
    ));
    // Elements are still checked.
    assert_eq!(kinds("let a be [1 + true]\n").len(), 2);
}

// ----------------------------------------------------------
// Cascading errors
// ----------------------------------------------------------

#[test]
fn test_one_mistake_is_reported_once() {
    // `1 + true` fails; the `when` condition then has no known type and adds nothing.
    assert_eq!(kinds("when 1 + true:\n    show 1\n").len(), 1);
    // The failed value gives `x` an unknown type, so using `x` later adds nothing.
    assert_eq!(
        kinds("let x be 1 + true\nlet y: bool be x\nshow x + 1\n").len(),
        1
    );
}

#[test]
fn test_comparison_still_gives_bool_after_an_operand_error() {
    // The comparison fails, but the result is still bool, so this is fine.
    assert_eq!(kinds("let b: bool be 1 is less than \"a\"\n").len(), 1);
}

// ----------------------------------------------------------
// Full pipeline
// ----------------------------------------------------------

#[test]
fn test_check_reports_name_errors_before_type_errors() {
    let program = parse("let x: f32 be 1\nshow y\n").unwrap();
    let errors = check(&program).unwrap_err();

    assert_eq!(errors.len(), 1);
    assert!(matches!(
        errors[0].kind,
        SemanticErrorKind::UndefinedName { .. }
    ));
}

#[test]
fn test_check_reports_type_errors_when_names_are_valid() {
    let program = parse("let x: f32 be 1\n").unwrap();
    let errors = check(&program).unwrap_err();

    assert_eq!(errors[0].kind, mismatch(Type::F32, Type::I32));
}

#[test]
fn test_check_types_alone_skips_unknown_names() {
    ok("let a be missing + 1\nshow missing\n");
}

#[test]
fn test_errors_are_sorted_by_position() {
    let errors =
        run_types("let a: bool be 1\nlet b: i32 be true\nlet c: char be 1.5\n").unwrap_err();
    let lines: Vec<usize> = errors.iter().map(|e| e.span.start.line).collect();

    assert_eq!(lines, vec![1, 2, 3]);
}

#[test]
fn test_error_message_and_position() {
    let errors = run_types("let x: f32 be 1\n").unwrap_err();

    assert_eq!(
        errors[0].to_string(),
        "expected f32, found i32 (there is no implicit conversion between i32 and f32) at line 1, column 15"
    );

    let errors = run_types("let x: i32 be true\n").unwrap_err();

    assert_eq!(
        errors[0].to_string(),
        "expected i32, found bool at line 1, column 15"
    );
}

#[test]
fn test_operator_error_message() {
    let errors = run_types("let x be 1 + true\n").unwrap_err();

    assert_eq!(
        errors[0].to_string(),
        "operator `+` cannot be applied to i32 and bool at line 1, column 10"
    );
}

#[test]
fn test_realistic_program() {
    let source = "\
use ml
define EPOCHS as 100
let learning_rate: f32 be 0.001
var loss: f32 be 1.0

define function accuracy(correct: f32, total: f32) returns f32:
    when total is equal to 0.0:
        return 0.0
    return correct / total

repeat for each epoch in 0..EPOCHS:
    set loss to loss - learning_rate
    when loss is less than 0.01 and epoch is at least 10:
        show accuracy(90.0, 100.0)
    otherwise:
        show loss
";

    let program = parse(source).unwrap();

    if let Err(errors) = check(&program) {
        panic!("{errors:?}");
    }
}