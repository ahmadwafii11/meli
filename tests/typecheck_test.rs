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

fn array(element: Type, length: usize) -> Type {
    Type::Array(Box::new(element), length)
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
fn test_unknown_generic_types_are_not_supported() {
    assert!(matches!(
        kinds("let x: Set[i32] be 1\n")[..],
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
        kinds("let x be \"a\" - \"b\"\n"),
        vec![invalid("-", Type::String)]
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
fn test_matrix_multiply_needs_tensors() {
    assert_eq!(kinds("let x be 1 @ 2\n"), vec![invalid("@", Type::I32)]);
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
fn test_a_builtin_is_not_a_value() {
    assert_eq!(
        kinds("let g be length\n"),
        vec![SemanticErrorKind::NotAValue {
            name: "length".to_string()
        }]
    );
    // A function the program defines is a value.
    ok("define function f() returns i32:\n    return 1\nlet g be f\n");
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

// ----------------------------------------------------------
// Arrays
// ----------------------------------------------------------

#[test]
fn test_array_literals_get_an_array_type() {
    ok("let xs be [1, 2, 3]\nlet ys: Array[i32, 3] be xs\n");
    ok("let fs: Array[f32, 2] be [1.0, 2.5]\n");
    ok("let ss: Array[String, 1] be [\"a\"]\n");
    ok("let m be [[1, 2], [3, 4]]\nlet n: Array[Array[i32, 2], 2] be m\n");
}

#[test]
fn test_array_length_is_part_of_the_type() {
    assert_eq!(
        kinds("let xs: Array[i32, 2] be [1, 2, 3]\n"),
        vec![mismatch(array(Type::I32, 2), array(Type::I32, 3))]
    );
}

#[test]
fn test_array_element_type_is_part_of_the_type() {
    assert_eq!(
        kinds("let xs: Array[f32, 2] be [1, 2]\n"),
        vec![mismatch(array(Type::F32, 2), array(Type::I32, 2))]
    );
}

#[test]
fn test_array_elements_must_have_the_same_type() {
    assert_eq!(
        kinds("let xs be [1, 2.0]\n"),
        vec![mismatch(Type::I32, Type::F32)]
    );
    assert_eq!(kinds("let xs be [1, true, 3]\n").len(), 1);
    assert_eq!(kinds("let xs be [[1, 2], [3]]\n").len(), 1);
}

#[test]
fn test_empty_array_is_not_supported() {
    assert_eq!(
        kinds("let xs be []\n"),
        vec![SemanticErrorKind::EmptyArrayLiteral]
    );
}

#[test]
fn test_arrays_of_ranges_are_rejected() {
    assert_eq!(
        kinds("let xs be [0..2]\n"),
        vec![SemanticErrorKind::InvalidElementType { found: Type::Range }]
    );
}

#[test]
fn test_array_type_arguments() {
    for source in [
        "let x: Array[i32] be [1]\n",
        "let x: Array[3, i32] be [1]\n",
        "let x: Array[i32, 3, 4] be [1]\n",
        "let x: Array[i32, i32] be [1]\n",
    ] {
        assert!(
            matches!(
                kinds(source)[..],
                [SemanticErrorKind::InvalidTypeArguments { .. }]
            ),
            "source: {source:?}"
        );
    }
}

#[test]
fn test_array_length_limits() {
    assert_eq!(
        kinds("let x: Array[i32, 0] be [1]\n"),
        vec![SemanticErrorKind::InvalidArrayLength]
    );
    assert_eq!(
        kinds("let x: Array[i32, 2147483648] be [1]\n"),
        vec![SemanticErrorKind::InvalidArrayLength]
    );
}

#[test]
fn test_unknown_element_type_in_an_array_type() {
    assert_eq!(
        kinds("let x: Array[Foo, 3] be [1, 2, 3]\n"),
        vec![SemanticErrorKind::UnknownType {
            name: "Foo".to_string()
        }]
    );
}

#[test]
fn test_indexing() {
    ok("let xs be [1, 2, 3]\nlet a: i32 be xs[0]\nlet b: i32 be xs[a]\n");
    ok("let m be [[1, 2], [3, 4]]\nlet row: Array[i32, 2] be m[0]\nlet v: i32 be m[0][1]\n");
    ok("let xs be [1.5]\nlet v: f32 be xs[0]\n");
}

#[test]
fn test_index_must_be_an_integer() {
    assert_eq!(
        kinds("let xs be [1, 2]\nshow xs[1.5]\n"),
        vec![SemanticErrorKind::IndexNotInteger { found: Type::F32 }]
    );
    assert_eq!(
        kinds("let xs be [1, 2]\nshow xs[true]\n"),
        vec![SemanticErrorKind::IndexNotInteger { found: Type::Bool }]
    );
}

#[test]
fn test_only_arrays_can_be_indexed() {
    assert_eq!(
        kinds("let a be 5\nshow a[0]\n"),
        vec![SemanticErrorKind::NotIndexable { found: Type::I32 }]
    );
    assert_eq!(
        kinds("let s be \"abc\"\nshow s[0]\n"),
        vec![SemanticErrorKind::NotIndexable {
            found: Type::String
        }]
    );
}

#[test]
fn test_literal_index_outside_the_array_is_a_compile_error() {
    let outside =
        |index: i64| vec![SemanticErrorKind::ConstantIndexOutOfBounds { index, length: 3 }];

    ok("let xs be [1, 2, 3]\nshow xs[0]\nshow xs[2]\n");
    assert_eq!(kinds("let xs be [1, 2, 3]\nshow xs[3]\n"), outside(3));
    assert_eq!(kinds("let xs be [1, 2, 3]\nshow xs[-1]\n"), outside(-1));
}

#[test]
fn test_computed_index_is_left_to_run_time() {
    ok("let xs be [1, 2, 3]\nlet i be 10\nshow xs[i]\nshow xs[1 + 5]\n");
}

#[test]
fn test_assigning_to_an_element() {
    ok("var xs be [1, 2, 3]\nset xs[0] to 5\nset xs[1] to xs[2] + 1\n");
    ok("var m be [[1, 2], [3, 4]]\nset m[0][1] to 9\nset m[1] to [7, 8]\n");
}

#[test]
fn test_element_assignment_types() {
    assert_eq!(
        kinds("var xs be [1, 2]\nset xs[0] to 2.0\n"),
        vec![mismatch(Type::I32, Type::F32)]
    );
    assert_eq!(
        kinds("var m be [[1, 2], [3, 4]]\nset m[0] to [7]\n"),
        vec![mismatch(array(Type::I32, 2), array(Type::I32, 1))]
    );
    assert_eq!(
        kinds("var xs be [1, 2]\nset xs[5] to 1\n"),
        vec![SemanticErrorKind::ConstantIndexOutOfBounds {
            index: 5,
            length: 2
        }]
    );
    assert_eq!(
        kinds("var a be 1\nset a[0] to 1\n"),
        vec![SemanticErrorKind::NotIndexable { found: Type::I32 }]
    );
}

#[test]
fn test_assigning_a_whole_array() {
    ok("var xs be [1, 2]\nset xs to [3, 4]\n");
    assert_eq!(
        kinds("var xs be [1, 2]\nset xs to [3, 4, 5]\n"),
        vec![mismatch(array(Type::I32, 2), array(Type::I32, 3))]
    );
}

#[test]
fn test_repeating_over_an_array() {
    ok("repeat for each x in [1, 2, 3]:\n    let y: i32 be x\n");
    ok("let names be [\"a\", \"b\"]\nrepeat for each n in names:\n    let s: String be n\n");
    ok("repeat for each row in [[1, 2], [3, 4]]:\n    let r: Array[i32, 2] be row\n");
    assert_eq!(
        kinds("repeat for each x in [1.0]:\n    let k: i32 be x\n"),
        vec![mismatch(Type::I32, Type::F32)]
    );
}

#[test]
fn test_length_gives_an_i32() {
    ok("let xs be [1, 2]\nlet n: i32 be length(xs)\nlet m: i32 be length([[1], [2]])\n");
    ok("let xs be [1, 2]\nrepeat for each i in 0..length(xs):\n    show xs[i]\n");
}

#[test]
fn test_length_needs_an_array() {
    assert_eq!(
        kinds("show length(5)\n"),
        vec![SemanticErrorKind::ExpectedArray { found: Type::I32 }]
    );
    assert_eq!(
        kinds("show length(true)\n"),
        vec![SemanticErrorKind::ExpectedArray { found: Type::Bool }]
    );
    ok("show length(\"abc\")\n");
}

#[test]
fn test_length_is_not_a_value() {
    assert_eq!(
        kinds("let f be length\n"),
        vec![SemanticErrorKind::NotAValue {
            name: "length".to_string()
        }]
    );
}

#[test]
fn test_a_program_may_define_its_own_length() {
    ok("define function length(a: i32) returns i32:\n    return a\nshow length(3)\n");
}

#[test]
fn test_arrays_as_parameters_and_results() {
    let sum =
        "define function sum(xs: Array[i32, 3]) returns i32:\n    return xs[0] + xs[1] + xs[2]\n";

    ok(&format!(
        "{sum}show sum([1, 2, 3])\nlet a be [4, 5, 6]\nshow sum(a)\n"
    ));
    assert_eq!(
        kinds(&format!("{sum}show sum([1, 2])\n")),
        vec![SemanticErrorKind::ArgumentTypeMismatch {
            function: "sum".to_string(),
            position: 1,
            expected: array(Type::I32, 3),
            found: array(Type::I32, 2),
        }]
    );
    ok("define function pair() returns Array[i32, 2]:\n    return [1, 2]\nlet p: Array[i32, 2] be pair()\n");
    assert_eq!(
        kinds("define function pair() returns Array[i32, 2]:\n    return [1.0, 2.0]\n"),
        vec![SemanticErrorKind::ReturnTypeMismatch {
            expected: array(Type::I32, 2),
            found: array(Type::F32, 2),
        }]
    );
}

#[test]
fn test_arrays_can_be_compared_for_equality_only() {
    ok("let a: bool be [1, 2] is equal to [1, 2]\nlet b be [[1], [2]] is not equal to [[1], [3]]\n");
    assert_eq!(
        kinds("show [1, 2] is equal to [1, 2, 3]\n"),
        vec![mismatched(
            "is equal to",
            array(Type::I32, 2),
            array(Type::I32, 3)
        )]
    );
    assert_eq!(
        kinds("show [1, 2] is less than [1, 3]\n"),
        vec![invalid("is less than", array(Type::I32, 2))]
    );
}

#[test]
fn test_arithmetic_on_arrays_is_rejected() {
    assert_eq!(
        kinds("show [1] + [2]\n"),
        vec![invalid("+", array(Type::I32, 1))]
    );
}

#[test]
fn test_an_array_is_not_a_condition() {
    assert_eq!(
        kinds("when [true]:\n    show 1\n"),
        vec![SemanticErrorKind::ConditionNotBool {
            found: array(Type::Bool, 1)
        }]
    );
}

#[test]
fn test_array_errors_do_not_cascade() {
    // The bad element is reported once; the array still has a usable type.
    assert_eq!(
        kinds("let xs be [1 + true, 2]\nlet n: i32 be xs[0]\n").len(),
        1
    );
    // Indexing a value of unknown type says nothing more.
    ok("let a be missing\nlet n: i32 be a[0]\n");
    // A bad index does not hide the element type.
    assert_eq!(kinds("let xs be [1, 2]\nlet n: bool be xs[1.5]\n").len(), 2);
}

#[test]
fn test_array_error_messages() {
    let errors = run_types("let xs: Array[i32, 2] be [1, 2, 3]\n").unwrap_err();

    assert_eq!(
        errors[0].to_string(),
        "expected Array[i32, 2], found Array[i32, 3] at line 1, column 26"
    );

    let errors = run_types("let xs be [1, 2, 3]\nshow xs[3]\n").unwrap_err();

    assert_eq!(
        errors[0].to_string(),
        "index 3 is out of bounds for an array of length 3 at line 2, column 9"
    );
}

// ----------------------------------------------------------
// Tensors
// ----------------------------------------------------------

fn tensor(shape: &[usize]) -> Type {
    Type::Tensor(shape.to_vec())
}

const A23: &str = "let a: Tensor[f32, 2, 3] be [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]]\n";
const B32: &str = "let b: Tensor[f32, 3, 2] be [[1.0, 0.0], [0.0, 1.0], [2.0, 2.0]]\n";

#[test]
fn test_tensor_type_display() {
    assert_eq!(tensor(&[2, 3]).to_string(), "Tensor[f32, 2, 3]");
    assert_eq!(tensor(&[4]).to_string(), "Tensor[f32, 4]");
}

#[test]
fn test_tensor_literals_with_an_annotation() {
    ok("let v: Tensor[f32, 3] be [1.0, 2.0, 3.0]\n");
    ok(A23);
    ok("let c: Tensor[f32, 2, 2, 2] be [[[1.0, 2.0], [3.0, 4.0]], [[5.0, 6.0], [7.0, 8.0]]]\n");
    ok("var v: Tensor[f32, 1] be [0.5]\n");
}

#[test]
fn test_tensor_literal_wrong_length() {
    assert_eq!(
        kinds("let v: Tensor[f32, 3] be [1.0, 2.0]\n"),
        vec![SemanticErrorKind::TensorLiteralLength {
            expected: 3,
            found: 2
        }]
    );
    // The inner dimension is checked for every row.
    assert_eq!(
        kinds("let m: Tensor[f32, 2, 2] be [[1.0, 2.0], [3.0]]\n"),
        vec![SemanticErrorKind::TensorLiteralLength {
            expected: 2,
            found: 1
        }]
    );
    assert_eq!(
        kinds("let m: Tensor[f32, 2, 2] be [[1.0, 2.0], [3.0, 4.0], [5.0, 6.0]]\n"),
        vec![SemanticErrorKind::TensorLiteralLength {
            expected: 2,
            found: 3
        }]
    );
}

#[test]
fn test_tensor_literal_elements_must_be_f32() {
    assert_eq!(
        kinds("let v: Tensor[f32, 2] be [1, 2.0]\n"),
        vec![mismatch(Type::F32, Type::I32)]
    );
    assert_eq!(
        kinds("let m: Tensor[f32, 2, 1] be [[1.0], 2.0]\n"),
        vec![mismatch(tensor(&[1]), Type::F32)]
    );
}

#[test]
fn test_tensor_row_can_be_a_variable() {
    ok("let r: Tensor[f32, 2] be [1.0, 2.0]\nlet m: Tensor[f32, 2, 2] be [r, [3.0, 4.0]]\n");
}

#[test]
fn test_tensor_without_an_annotation_is_an_array() {
    // Only an annotation turns a literal into a tensor.
    assert_eq!(
        kinds("let x: Tensor[f32, 2] be [1.0, 2.0]\nlet y: Array[f32, 2] be x\n"),
        vec![mismatch(array(Type::F32, 2), tensor(&[2]))]
    );
    assert_eq!(
        kinds("let x be [1.0, 2.0]\nlet y: Tensor[f32, 2] be x\n"),
        vec![mismatch(tensor(&[2]), array(Type::F32, 2))]
    );
}

#[test]
fn test_tensor_type_arguments() {
    for source in [
        "let x: Tensor[f32] be [1.0]\n",
        "let x: Tensor[i32, 2] be [1]\n",
        "let x: Tensor[2, 3] be [1.0]\n",
        "let x: Tensor[f32, f32] be [1.0]\n",
    ] {
        assert!(
            matches!(
                kinds(source)[..],
                [SemanticErrorKind::InvalidTypeArguments { .. }]
            ),
            "source: {source:?}"
        );
    }
}

#[test]
fn test_tensor_dimension_must_be_positive() {
    assert_eq!(
        kinds("let x: Tensor[f32, 0] be [1.0]\n"),
        vec![SemanticErrorKind::InvalidTensorDimension]
    );
    assert_eq!(
        kinds("let x: Tensor[f32, 2, 2147483648] be [1.0]\n"),
        vec![SemanticErrorKind::InvalidTensorDimension]
    );
}

#[test]
fn test_tensor_elementwise_operators() {
    for op in ["+", "-", "*", "/"] {
        ok(&format!("{A23}let c be a {op} a\n"));
        ok(&format!("{A23}let c be a {op} 2.0\n"));
        ok(&format!("{A23}let c be 2.0 {op} a\n"));
    }

    ok(&format!("{A23}let c: Tensor[f32, 2, 3] be a + a * 2.0\n"));
    ok(&format!("{A23}let c: Tensor[f32, 2, 3] be -a\n"));
}

#[test]
fn test_tensor_elementwise_shape_mismatch() {
    assert_eq!(
        kinds(&format!("{A23}{B32}let c be a + b\n")),
        vec![SemanticErrorKind::TensorShapeMismatch {
            operator: "+",
            left: tensor(&[2, 3]),
            right: tensor(&[3, 2]),
        }]
    );
}

#[test]
fn test_tensor_operator_errors() {
    // No implicit conversion from i32, and no remainder for tensors.
    assert_eq!(
        kinds(&format!("{A23}let c be a * 2\n")),
        vec![mismatched("*", tensor(&[2, 3]), Type::I32)]
    );
    assert_eq!(
        kinds(&format!("{A23}let c be a % 2.0\n")),
        vec![mismatched("%", tensor(&[2, 3]), Type::F32)]
    );
    assert_eq!(
        kinds(&format!("{A23}let c be a % a\n")),
        vec![invalid("%", tensor(&[2, 3]))]
    );
}

#[test]
fn test_tensor_equality_but_not_order() {
    ok(&format!("{A23}let same be a is equal to a\n"));
    ok(&format!("{A23}let diff be a is not equal to a\n"));
    assert_eq!(
        kinds(&format!("{A23}let c be a is less than a\n")),
        vec![invalid("is less than", tensor(&[2, 3]))]
    );
    assert_eq!(
        kinds(&format!("{A23}{B32}let c be a is equal to b\n")),
        vec![mismatched("is equal to", tensor(&[2, 3]), tensor(&[3, 2]))]
    );
}

#[test]
fn test_matrix_multiply_shapes() {
    ok(&format!(
        "{A23}{B32}let c: Tensor[f32, 2, 2] be a @ b\nlet d: Tensor[f32, 3, 3] be b @ a\n"
    ));
    // The result shape is checked by the annotation.
    assert_eq!(
        kinds(&format!("{A23}{B32}let c: Tensor[f32, 3, 3] be a @ b\n")),
        vec![mismatch(tensor(&[3, 3]), tensor(&[2, 2]))]
    );
    // A chain: (2,3) @ (3,2) @ (2,3) is (2,3).
    ok(&format!(
        "{A23}{B32}let c: Tensor[f32, 2, 3] be a @ b @ a\n"
    ));
}

#[test]
fn test_matrix_multiply_inner_dimensions_must_agree() {
    assert_eq!(
        kinds(&format!("{A23}let c be a @ a\n")),
        vec![SemanticErrorKind::MatrixMultiplyShape {
            left: tensor(&[2, 3]),
            right: tensor(&[2, 3]),
        }]
    );
}

#[test]
fn test_matrix_multiply_needs_two_dimensions() {
    assert_eq!(
        kinds("let v: Tensor[f32, 3] be [1.0, 2.0, 3.0]\nlet c be v @ v\n"),
        vec![SemanticErrorKind::MatrixMultiplyShape {
            left: tensor(&[3]),
            right: tensor(&[3]),
        }]
    );
    assert_eq!(
        kinds(&format!("{A23}let c be a @ 2.0\n")),
        vec![mismatched("@", tensor(&[2, 3]), Type::F32)]
    );
}

#[test]
fn test_matrix_multiply_error_message() {
    let errors = run_types(&format!("{A23}let c be a @ a\n")).unwrap_err();

    assert_eq!(
        errors[0].kind.to_string(),
        "cannot multiply Tensor[f32, 2, 3] by Tensor[f32, 2, 3]: the inner dimensions 3 and 2 differ"
    );
}

#[test]
fn test_tensor_indexing() {
    ok(&format!(
        "{A23}let row: Tensor[f32, 3] be a[1]\nlet x: f32 be a[1][2]\n"
    ));
    assert_eq!(
        kinds(&format!("{A23}let x: i32 be a[0][0]\n")),
        vec![mismatch(Type::I32, Type::F32)]
    );
    assert_eq!(
        kinds(&format!("{A23}let x be a[0][0][0]\n")),
        vec![SemanticErrorKind::NotIndexable { found: Type::F32 }]
    );
}

#[test]
fn test_tensor_constant_index_out_of_bounds() {
    assert_eq!(
        kinds(&format!("{A23}let r be a[2]\n")),
        vec![SemanticErrorKind::ConstantIndexOutOfBounds {
            index: 2,
            length: 2
        }]
    );
    assert_eq!(
        kinds(&format!("{A23}let x be a[0][3]\n")),
        vec![SemanticErrorKind::ConstantIndexOutOfBounds {
            index: 3,
            length: 3
        }]
    );
}

#[test]
fn test_tensor_element_assignment() {
    ok("var a: Tensor[f32, 2, 2] be [[1.0, 2.0], [3.0, 4.0]]\nset a[0][1] to 9.0\n");
    // A whole row can be replaced by a literal or a tensor of the row shape.
    ok("var a: Tensor[f32, 2, 2] be [[1.0, 2.0], [3.0, 4.0]]\nset a[0] to [5.0, 6.0]\n");
    ok("var a: Tensor[f32, 2, 2] be [[1.0, 2.0], [3.0, 4.0]]\nset a to [[0.0, 0.0], [0.0, 0.0]]\n");
    assert_eq!(
        kinds("var a: Tensor[f32, 2, 2] be [[1.0, 2.0], [3.0, 4.0]]\nset a[0][1] to 9\n"),
        vec![mismatch(Type::F32, Type::I32)]
    );
    assert_eq!(
        kinds("var a: Tensor[f32, 2, 2] be [[1.0, 2.0], [3.0, 4.0]]\nset a[0] to [5.0]\n"),
        vec![SemanticErrorKind::TensorLiteralLength {
            expected: 2,
            found: 1
        }]
    );
}

#[test]
fn test_tensor_length_and_iteration() {
    ok(&format!(
        "{A23}let n: i32 be length(a)\nlet m: i32 be length(a[0])\n"
    ));
    ok(&format!(
        "{A23}repeat for each row in a:\n    let r: Tensor[f32, 3] be row\n    repeat for each x in row:\n        let y: f32 be x\n"
    ));
}

#[test]
fn test_tensor_functions() {
    ok("define function scale(t: Tensor[f32, 2, 2]) returns Tensor[f32, 2, 2]:\n    return t * 0.5\n\nlet r: Tensor[f32, 2, 2] be scale([[1.0, 2.0], [3.0, 4.0]])\n");
    ok("define function id() returns Tensor[f32, 2]:\n    return [1.0, 2.0]\n");
    assert_eq!(
        kinds("define function f(t: Tensor[f32, 2]) returns f32:\n    return t[0]\n\nlet x be f([1.0, 2.0, 3.0])\n"),
        vec![SemanticErrorKind::TensorLiteralLength {
            expected: 2,
            found: 3
        }]
    );
    assert!(matches!(
        kinds("define function f(t: Tensor[f32, 2]) returns f32:\n    return t[0]\n\nlet x be f(1.0)\n")[..],
        [SemanticErrorKind::ArgumentTypeMismatch { .. }]
    ));
}

#[test]
fn test_tensor_errors_do_not_cascade() {
    // The unknown name is a name error; here only the type error counts.
    assert_eq!(
        kinds("let a: Tensor[f32, 2] be [1, 2]\nlet b be a + a\n").len(),
        2
    );
    assert_eq!(
        kinds("let a: Tensor[f32, 0] be [1.0]\nlet b be a + a\n"),
        vec![SemanticErrorKind::InvalidTensorDimension]
    );
}

// ----------------------------------------------------------
// ML built-ins: zeros, ones, transpose, sum, relu, exp
// ----------------------------------------------------------

#[test]
fn test_zeros_and_ones_give_a_tensor_of_the_written_shape() {
    ok("let z: Tensor[f32, 2, 3] be zeros(2, 3)\n");
    ok("let o: Tensor[f32, 4] be ones(4)\n");
    ok("let c: Tensor[f32, 2, 2, 2] be ones(2, 2, 2)\n");
    // The shape is known without an annotation.
    ok("let z be zeros(2, 3)\nlet t: Tensor[f32, 3, 2] be transpose(z)\n");
    assert_eq!(
        kinds("let z: Tensor[f32, 3, 2] be zeros(2, 3)\n"),
        vec![mismatch(tensor(&[3, 2]), tensor(&[2, 3]))]
    );
}

#[test]
fn test_zeros_and_ones_need_literal_positive_dimensions() {
    for source in [
        "let z be zeros()\n",
        "let n be 2\nlet z be zeros(n, 2)\n",
        "let z be ones(1.5)\n",
        "let z be ones(2 + 1)\n",
    ] {
        assert!(
            matches!(
                kinds(source)[..],
                [SemanticErrorKind::InvalidTensorShapeArguments { .. }]
            ),
            "source: {source:?}"
        );
    }

    assert_eq!(
        kinds("let z be zeros(0, 2)\n"),
        vec![SemanticErrorKind::InvalidTensorDimension]
    );
    assert_eq!(
        kinds("let z be zeros(-1)\n"),
        vec![SemanticErrorKind::InvalidTensorDimension]
    );
}

#[test]
fn test_zeros_has_a_size_limit() {
    ok("let z be zeros(1024, 1024)\n");
    assert!(matches!(
        kinds("let z be zeros(1025, 1024)\n")[..],
        [SemanticErrorKind::TensorTooLarge { .. }]
    ));
    // The product cannot overflow.
    assert!(matches!(
        kinds("let z be ones(2147483647, 2147483647, 2147483647)\n")[..],
        [SemanticErrorKind::TensorTooLarge { .. }]
    ));
}

#[test]
fn test_transpose_swaps_the_dimensions() {
    ok(&format!("{A23}let t: Tensor[f32, 3, 2] be transpose(a)\n"));
    ok(&format!(
        "{A23}let r: Tensor[f32, 2, 2] be a @ transpose(a)\n"
    ));
    assert_eq!(
        kinds("let t be transpose(ones(3))\n"),
        vec![SemanticErrorKind::ExpectedTensor {
            found: tensor(&[3]),
            needs: "a 2-dimensional tensor"
        }]
    );
    assert_eq!(
        kinds("let t be transpose(1.0)\n"),
        vec![SemanticErrorKind::ExpectedTensor {
            found: Type::F32,
            needs: "a 2-dimensional tensor"
        }]
    );
}

#[test]
fn test_sum_gives_an_f32() {
    ok(&format!("{A23}let s: f32 be sum(a)\n"));
    ok("let s: f32 be sum(ones(2, 2, 2))\n");
    assert_eq!(
        kinds("let s be sum(1.0)\n"),
        vec![SemanticErrorKind::ExpectedTensor {
            found: Type::F32,
            needs: "a tensor, or a list of i32 or f32"
        }]
    );
    assert_eq!(
        kinds("let xs: Array[bool, 2] be [true, false]\nlet s be sum(xs)\n"),
        vec![SemanticErrorKind::ExpectedTensor {
            found: array(Type::Bool, 2),
            needs: "a tensor, or a list of i32 or f32"
        }]
    );
}

#[test]
fn test_relu_and_exp_keep_the_type() {
    for function in ["relu", "exp"] {
        ok(&format!("let x: f32 be {function}(1.5)\n"));
        ok(&format!("{A23}let t: Tensor[f32, 2, 3] be {function}(a)\n"));
        assert_eq!(
            kinds(&format!("let x be {function}(1)\n")),
            vec![SemanticErrorKind::ExpectedTensor {
                found: Type::I32,
                needs: "an f32 or a tensor"
            }],
            "function: {function}"
        );
    }
}

#[test]
fn test_builtins_can_be_combined() {
    ok(&format!(
        "{A23}{B32}let y: Tensor[f32, 2, 2] be relu(a @ b + ones(2, 2))\nlet total: f32 be sum(exp(y)) / 2.0\n"
    ));
}

#[test]
fn test_builtin_errors_do_not_cascade() {
    // The bad argument is one error; the result still has a usable type.
    assert_eq!(
        kinds("let t: Tensor[f32, 2, 2] be transpose(1.0)\nlet s: f32 be sum(t)\n").len(),
        1
    );
    assert_eq!(kinds("let s: f32 be sum(1)\n").len(), 1);
}

#[test]
fn test_a_program_may_hide_a_builtin() {
    ok("define function sum(a: i32, b: i32) returns i32:\n    return a + b\nlet x: i32 be sum(1, 2)\n");
    ok("let relu be 5\nlet y: i32 be relu\n");
}

#[test]
fn test_new_builtins_check_their_argument_count_in_name_resolution() {
    let errors = melilang::semantic::analyze(
        &melilang::parser::parse("let s be sum(ones(2), ones(2))\n").unwrap(),
    )
    .unwrap_err();

    assert_eq!(errors.len(), 1);
    assert!(matches!(
        errors[0].kind,
        SemanticErrorKind::WrongArgumentCount {
            expected: 1,
            found: 2,
            ..
        }
    ));
}

#[test]
fn test_calling_a_variable_that_is_not_a_function() {
    assert_eq!(
        kinds("let x be 1\nshow x(2)\n"),
        vec![SemanticErrorKind::ExpressionNotCallable { found: Type::I32 }]
    );
}