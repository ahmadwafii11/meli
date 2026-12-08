use melilang::diagnostic::Diagnostic;
use melilang::driver::{compile, run_source, RunError};
use melilang::interpreter::{self, RuntimeError, RuntimeErrorKind, MAX_CALL_DEPTH};

// Runs a program and returns everything it printed.
fn run(source: &str) -> String {
    let mut output = Vec::new();

    if let Err(error) = run_source(source, &mut output) {
        panic!("program failed: {error:?}\nsource: {source:?}");
    }

    String::from_utf8(output).unwrap()
}

// Runs a program that must fail while running. Returns the output printed so far and the error.
fn run_failing(source: &str) -> (String, RuntimeError) {
    let program = compile(source).unwrap_or_else(|d| panic!("compile failed: {d:?}"));
    let mut output = Vec::new();

    match interpreter::run(&program, &mut output) {
        Ok(()) => panic!("expected a runtime error for {source:?}"),
        Err(error) => (String::from_utf8(output).unwrap(), error),
    }
}

fn error_kind(source: &str) -> RuntimeErrorKind {
    run_failing(source).1.kind
}

// ----------------------------------------------------------
// show
// ----------------------------------------------------------

#[test]
fn test_show_each_type() {
    assert_eq!(run("show 42\n"), "42\n");
    assert_eq!(run("show -7\n"), "-7\n");
    assert_eq!(run("show true\nshow false\n"), "true\nfalse\n");
    assert_eq!(run("show \"hello\"\n"), "hello\n");
    assert_eq!(run("show 'x'\n"), "x\n");
    assert_eq!(run("show \"日本\"\n"), "日本\n");
    assert_eq!(run("show 0..3\n"), "0..3\n");
}

#[test]
fn test_show_floats_always_have_a_decimal_point() {
    assert_eq!(run("show 1.0\n"), "1.0\n");
    assert_eq!(run("show 0.5\n"), "0.5\n");
    assert_eq!(run("show 3.0 * 2.0\n"), "6.0\n");
    assert_eq!(run("show 1.5 + 2.25\n"), "3.75\n");
    assert_eq!(run("show 1.0 / 3.0\n"), "0.33333334\n");
    assert_eq!(run("show 1e10\n"), "10000000000.0\n");
    assert_eq!(run("show -0.0\n"), "-0.0\n");
}

#[test]
fn test_float_special_values() {
    assert_eq!(run("show 1.0 / 0.0\n"), "inf\n");
    assert_eq!(run("show -1.0 / 0.0\n"), "-inf\n");
    assert_eq!(run("show 0.0 / 0.0\n"), "NaN\n");
}

#[test]
fn test_show_decodes_escape_sequences() {
    assert_eq!(run("show \"a\\tb\"\n"), "a\tb\n");
    assert_eq!(run("show \"say \\\"hi\\\"\"\n"), "say \"hi\"\n");
    assert_eq!(run("show '\\n'\n"), "\n\n");
    assert_eq!(run("show '\\''\n"), "'\n");
}

#[test]
fn test_each_show_ends_with_a_new_line() {
    assert_eq!(run("show 1\nshow 2\nshow 3\n"), "1\n2\n3\n");
    assert_eq!(run(""), "");
}

// ----------------------------------------------------------
// Arithmetic
// ----------------------------------------------------------

#[test]
fn test_integer_arithmetic() {
    assert_eq!(run("show 2 + 3 * 4\n"), "14\n");
    assert_eq!(run("show (2 + 3) * 4\n"), "20\n");
    assert_eq!(run("show 10 - 2 - 3\n"), "5\n");
    assert_eq!(run("show 100 / 5 / 2\n"), "10\n");
}

#[test]
fn test_integer_division_truncates_toward_zero() {
    assert_eq!(run("show 7 / 2\n"), "3\n");
    assert_eq!(run("show -7 / 2\n"), "-3\n");
    assert_eq!(run("show -7 % 2\n"), "-1\n");
    assert_eq!(run("show 7 % -2\n"), "1\n");
}

#[test]
fn test_i32_limits() {
    assert_eq!(run("show 2147483647\n"), "2147483647\n");
    assert_eq!(run("show -2147483648\n"), "-2147483648\n");
    assert_eq!(run("show 2147483646 + 1\n"), "2147483647\n");
}

#[test]
fn test_integer_overflow_is_an_error() {
    for source in [
        "show 2147483647 + 1\n",
        "show 2147483647 * 2\n",
        "show -2147483648 - 1\n",
        "show -(-2147483648)\n",
        "show -2147483648 / -1\n",
        "show -2147483648 % -1\n",
    ] {
        assert_eq!(
            error_kind(source),
            RuntimeErrorKind::IntegerOverflow,
            "source: {source:?}"
        );
    }
}

#[test]
fn test_division_by_zero_is_an_error() {
    assert_eq!(error_kind("show 1 / 0\n"), RuntimeErrorKind::DivisionByZero);
    assert_eq!(error_kind("show 1 % 0\n"), RuntimeErrorKind::DivisionByZero);
    assert_eq!(
        error_kind("let z be 0\nshow 10 / z\n"),
        RuntimeErrorKind::DivisionByZero
    );
}

#[test]
fn test_float_arithmetic_follows_ieee() {
    assert_eq!(run("show 7.5 % 2.0\n"), "1.5\n");
    assert_eq!(run("show -2.5 * 2.0\n"), "-5.0\n");
}

// ----------------------------------------------------------
// Comparison and logic
// ----------------------------------------------------------

#[test]
fn test_comparisons() {
    assert_eq!(run("show 1 is less than 2\n"), "true\n");
    assert_eq!(run("show 2 is less than 2\n"), "false\n");
    assert_eq!(run("show 2 is at most 2\n"), "true\n");
    assert_eq!(run("show 3 is at least 4\n"), "false\n");
    assert_eq!(run("show 3 is greater than 2\n"), "true\n");
    assert_eq!(run("show 1.5 is at least 1.5\n"), "true\n");
    assert_eq!(run("show 'a' is less than 'b'\n"), "true\n");
}

#[test]
fn test_equality_of_every_type() {
    assert_eq!(run("show 1 is equal to 1\n"), "true\n");
    assert_eq!(run("show 1 is not equal to 1\n"), "false\n");
    assert_eq!(run("show \"a\" is equal to \"a\"\n"), "true\n");
    assert_eq!(run("show \"a\" is equal to \"b\"\n"), "false\n");
    assert_eq!(run("show true is equal to false\n"), "false\n");
    assert_eq!(run("show 'x' is equal to 'x'\n"), "true\n");
}

#[test]
fn test_nan_is_never_equal_or_ordered() {
    assert_eq!(run("show 0.0 / 0.0 is equal to 0.0 / 0.0\n"), "false\n");
    assert_eq!(run("show 0.0 / 0.0 is not equal to 0.0 / 0.0\n"), "true\n");
    assert_eq!(run("show 0.0 / 0.0 is less than 1.0\n"), "false\n");
    assert_eq!(run("show 0.0 / 0.0 is at least 1.0\n"), "false\n");
}

#[test]
fn test_logical_operators() {
    assert_eq!(run("show true and false\n"), "false\n");
    assert_eq!(run("show true or false\n"), "true\n");
    assert_eq!(run("show not true\n"), "false\n");
    assert_eq!(run("show not (1 is equal to 2)\n"), "true\n");
    assert_eq!(run("show true or false and false\n"), "true\n");
}

#[test]
fn test_and_or_skip_the_right_side_when_decided() {
    assert_eq!(run("show false and 1 / 0 is equal to 0\n"), "false\n");
    assert_eq!(run("show true or 1 / 0 is equal to 0\n"), "true\n");
    assert_eq!(
        error_kind("show true and 1 / 0 is equal to 0\n"),
        RuntimeErrorKind::DivisionByZero
    );
    assert_eq!(
        error_kind("show false or 1 / 0 is equal to 0\n"),
        RuntimeErrorKind::DivisionByZero
    );
}

// ----------------------------------------------------------
// Variables and scopes
// ----------------------------------------------------------

#[test]
fn test_variables_and_assignment() {
    assert_eq!(
        run("let x be 5\nvar y be x * 2\nset y to y + 1\nshow y\n"),
        "11\n"
    );
}

#[test]
fn test_constants() {
    assert_eq!(run("define N as 3 * 4\nshow N\n"), "12\n");
}

#[test]
fn test_value_is_evaluated_before_the_name_exists() {
    assert_eq!(
        run("let x be 1\nwhen true:\n    let x be x + 1\n    show x\nshow x\n"),
        "2\n1\n"
    );
}

#[test]
fn test_shadowing_does_not_change_the_outer_variable() {
    assert_eq!(
        run("let x be 1\nwhen true:\n    let x be 2\n    show x\nshow x\n"),
        "2\n1\n"
    );
}

#[test]
fn test_assignment_reaches_the_variable_in_an_outer_block() {
    assert_eq!(
        run("var x be 1\nwhen true:\n    set x to 5\nshow x\n"),
        "5\n"
    );
}

#[test]
fn test_assignment_changes_the_nearest_variable() {
    assert_eq!(
        run("var x be 1\nwhen true:\n    var x be 10\n    set x to 20\n    show x\nshow x\n"),
        "20\n1\n"
    );
}

// ----------------------------------------------------------
// Control flow
// ----------------------------------------------------------

#[test]
fn test_when_otherwise_chain() {
    let program = |n: i32| {
        format!(
            "let n be {n}\nwhen n is less than 0:\n    show \"negative\"\notherwise when n is equal to 0:\n    show \"zero\"\notherwise when n is less than 10:\n    show \"small\"\notherwise:\n    show \"large\"\n"
        )
    };

    assert_eq!(run(&program(-5)), "negative\n");
    assert_eq!(run(&program(0)), "zero\n");
    assert_eq!(run(&program(7)), "small\n");
    assert_eq!(run(&program(70)), "large\n");
}

#[test]
fn test_only_the_first_true_branch_runs() {
    assert_eq!(
        run("when true:\n    show 1\notherwise when true:\n    show 2\notherwise:\n    show 3\n"),
        "1\n"
    );
}

#[test]
fn test_a_condition_without_otherwise_can_skip() {
    assert_eq!(run("when false:\n    show 1\nshow 2\n"), "2\n");
}

#[test]
fn test_while_loop() {
    assert_eq!(
        run("var total be 0\nvar i be 1\nrepeat while i is at most 5:\n    set total to total + i\n    set i to i + 1\nshow total\n"),
        "15\n"
    );
    assert_eq!(run("repeat while false:\n    show 1\nshow 2\n"), "2\n");
}

#[test]
fn test_for_loop_over_a_range() {
    assert_eq!(
        run("repeat for each i in 0..4:\n    show i\n"),
        "0\n1\n2\n3\n"
    );
}

#[test]
fn test_range_end_is_exclusive_and_may_be_empty() {
    assert_eq!(
        run("repeat for each i in 3..3:\n    show i\nshow \"done\"\n"),
        "done\n"
    );
    assert_eq!(
        run("repeat for each i in 5..1:\n    show i\nshow \"done\"\n"),
        "done\n"
    );
    assert_eq!(
        run("repeat for each i in -2..1:\n    show i\n"),
        "-2\n-1\n0\n"
    );
}

#[test]
fn test_range_bounds_are_expressions() {
    assert_eq!(
        run("let n be 2\nrepeat for each i in n..n * 2 + 1:\n    show i\n"),
        "2\n3\n4\n"
    );
}

#[test]
fn test_a_range_can_be_stored() {
    assert_eq!(
        run("let r be 1..3\nrepeat for each i in r:\n    show i\n"),
        "1\n2\n"
    );
}

#[test]
fn test_nested_loops() {
    assert_eq!(
        run("repeat for each i in 1..3:\n    repeat for each j in 1..3:\n        show i * j\n"),
        "1\n2\n2\n4\n"
    );
}

#[test]
fn test_names_declared_in_a_loop_start_fresh_each_time() {
    assert_eq!(
        run("repeat for each i in 0..3:\n    var acc be 0\n    set acc to acc + i\n    show acc\n"),
        "0\n1\n2\n"
    );
}

#[test]
fn test_loop_variable_does_not_leak_into_the_next_run() {
    assert_eq!(
        run("repeat for each i in 0..2:\n    show i\nrepeat for each i in 5..7:\n    show i\n"),
        "0\n1\n5\n6\n"
    );
}

// ----------------------------------------------------------
// Functions
// ----------------------------------------------------------

const FACTORIAL: &str = "define function factorial(n: i32) returns i32:\n    when n is at most 1:\n        return 1\n    return n * factorial(n - 1)\n";

#[test]
fn test_recursive_function() {
    assert_eq!(
        run(&format!("{FACTORIAL}show factorial(10)\n")),
        "3628800\n"
    );
    assert_eq!(run(&format!("{FACTORIAL}show factorial(1)\n")), "1\n");
}

#[test]
fn test_recursion_overflow_is_reported() {
    assert_eq!(
        error_kind(&format!("{FACTORIAL}show factorial(13)\n")),
        RuntimeErrorKind::IntegerOverflow
    );
}

#[test]
fn test_fibonacci() {
    let source = "define function fib(n: i32) returns i32:\n    when n is less than 2:\n        return n\n    return fib(n - 1) + fib(n - 2)\nshow fib(15)\n";

    assert_eq!(run(source), "610\n");
}

#[test]
fn test_function_called_before_its_definition() {
    assert_eq!(
        run("show twice(4)\ndefine function twice(n: i32) returns i32:\n    return n * 2\n"),
        "8\n"
    );
}

#[test]
fn test_function_inside_a_block_is_declared_first() {
    assert_eq!(
        run("when true:\n    show inner()\n    define function inner() returns i32:\n        return 7\n"),
        "7\n"
    );
}

#[test]
fn test_function_without_a_return_type() {
    assert_eq!(
        run("define function greet(name: String):\n    show name\n    show \"!\"\ngreet(\"a\")\ngreet(\"b\")\n"),
        "a\n!\nb\n!\n"
    );
}

#[test]
fn test_bare_return_ends_a_function() {
    assert_eq!(
        run("define function f(n: i32):\n    when n is equal to 0:\n        return\n    show n\nf(0)\nf(1)\n"),
        "1\n"
    );
}

#[test]
fn test_return_leaves_loops_and_blocks() {
    let source = "define function first_over(limit: i32) returns i32:\n    repeat for each i in 0..100:\n        when i * i is greater than limit:\n            return i\n    return -1\n";

    assert_eq!(run(&format!("{source}show first_over(50)\n")), "8\n");
    assert_eq!(run(&format!("{source}show first_over(100000)\n")), "-1\n");
}

#[test]
fn test_return_inside_a_while_loop() {
    assert_eq!(
        run("define function f() returns i32:\n    var n be 0\n    repeat while true:\n        set n to n + 1\n        when n is equal to 4:\n            return n\nshow f()\n"),
        "4\n"
    );
}

#[test]
fn test_result_of_a_call_statement_is_discarded() {
    assert_eq!(
        run("define function f() returns i32:\n    return 1\nf()\nshow 2\n"),
        "2\n"
    );
}

#[test]
fn test_arguments_are_evaluated_left_to_right() {
    assert_eq!(
        run("define function tick(n: i32) returns i32:\n    show n\n    return n\ndefine function add(a: i32, b: i32) returns i32:\n    return a + b\nshow add(tick(1), tick(2))\n"),
        "1\n2\n3\n"
    );
}

#[test]
fn test_function_sees_its_own_scope_not_the_callers() {
    // `f` uses the global N. `g` has its own N, but that must not leak into `f`.
    let source = "\
define N as 10
define function f() returns i32:
    return N
define function g() returns i32:
    let N be 99
    return f()
show g()
show N
";

    assert_eq!(run(source), "10\n10\n");
}

#[test]
fn test_nested_function_sees_enclosing_constants() {
    let source = "\
define function outer() returns i32:
    define K as 5
    define function inner() returns i32:
        return K * 2
    return inner()
show outer()
";

    assert_eq!(run(source), "10\n");
}

#[test]
fn test_each_call_has_its_own_variables() {
    let source = "\
define function count(n: i32) returns i32:
    var total be 0
    repeat for each i in 0..n:
        set total to total + 1
    return total
show count(3)
show count(5)
show count(3)
";

    assert_eq!(run(source), "3\n5\n3\n");
}

#[test]
fn test_function_used_before_a_constant_it_needs_is_defined() {
    let source = "show f()\ndefine N as 1\ndefine function f() returns i32:\n    return N\n";

    assert_eq!(
        error_kind(source),
        RuntimeErrorKind::UninitializedName {
            name: "N".to_string()
        }
    );
}

// ----------------------------------------------------------
// Call depth
// ----------------------------------------------------------

const COUNT_DOWN: &str = "define function down(n: i32) returns i32:\n    when n is equal to 0:\n        return 0\n    return down(n - 1)\n";

#[test]
fn test_the_deepest_allowed_call_chain() {
    // down(999) makes exactly 1000 nested calls.
    assert_eq!(MAX_CALL_DEPTH, 1000);
    assert_eq!(run(&format!("{COUNT_DOWN}show down(999)\n")), "0\n");
}

#[test]
fn test_one_call_too_many() {
    assert_eq!(
        error_kind(&format!("{COUNT_DOWN}show down(1000)\n")),
        RuntimeErrorKind::StackOverflow { limit: 1000 }
    );
}

#[test]
fn test_infinite_recursion_is_an_error_not_a_crash() {
    assert_eq!(
        error_kind("define function f() returns i32:\n    return f()\nshow f()\n"),
        RuntimeErrorKind::StackOverflow { limit: 1000 }
    );
}

#[test]
fn test_deep_recursion_inside_nested_blocks_and_expressions() {
    let source = "\
define function sum(n: i32) returns i32:
    repeat while true:
        when n is equal to 0:
            return 0
        otherwise:
            return n + (1 * (0 + sum(n - 1)))
show sum(999)
";

    assert_eq!(run(source), "499500\n");
}

// ----------------------------------------------------------
// Errors
// ----------------------------------------------------------

#[test]
fn test_output_before_a_runtime_error_is_kept() {
    let (output, error) = run_failing("show 1\nshow 2\nshow 1 / 0\nshow 3\n");

    assert_eq!(output, "1\n2\n");
    assert_eq!(error.kind, RuntimeErrorKind::DivisionByZero);
}

#[test]
fn test_runtime_error_position_is_the_failing_expression() {
    let (_, error) = run_failing("let a be 5\nshow a / (a - 5)\n");

    assert_eq!(error.span.start.line, 2);
    assert_eq!(error.span.start.column, 6);
    assert_eq!(error.to_string(), "division by zero at line 2, column 6");
}

#[test]
fn test_stack_overflow_points_at_the_call() {
    let (_, error) = run_failing("define function f() returns i32:\n    return f()\nshow f()\n");

    assert_eq!(error.span.start.line, 2);
}

#[test]
fn test_compile_errors_stop_the_program_before_it_runs() {
    let mut output = Vec::new();
    let result = run_source("show 1\nshow missing\n", &mut output);

    assert!(matches!(result, Err(RunError::Compile(ref d)) if d.len() == 1));
    assert!(
        output.is_empty(),
        "nothing may run when the program has errors"
    );
}

#[test]
fn test_runtime_error_becomes_a_diagnostic() {
    let mut output = Vec::new();

    match run_source("show 1 / 0\n", &mut output) {
        Err(RunError::Runtime(Diagnostic { label, message, .. })) => {
            assert_eq!(label, "runtime error");
            assert_eq!(message, "division by zero");
        }
        other => panic!("unexpected result: {other:?}"),
    }
}

// ----------------------------------------------------------
// Arrays
// ----------------------------------------------------------

#[test]
fn test_show_arrays() {
    assert_eq!(run("show [1, 2, 3]\n"), "[1, 2, 3]\n");
    assert_eq!(run("show [1.0, 2.5]\n"), "[1.0, 2.5]\n");
    assert_eq!(run("show [true, false]\n"), "[true, false]\n");
    assert_eq!(run("show [[1, 2], [3, 4]]\n"), "[[1, 2], [3, 4]]\n");
}

#[test]
fn test_text_inside_an_array_is_quoted() {
    assert_eq!(run("show [\"a\", \"b\"]\n"), "[\"a\", \"b\"]\n");
    assert_eq!(run("show ['x', 'y']\n"), "['x', 'y']\n");
    assert_eq!(run("show [\"say \\\"hi\\\"\"]\n"), "[\"say \\\"hi\\\"\"]\n");
    // On its own, text is still shown without quotes.
    assert_eq!(run("let xs be [\"a\"]\nshow xs[0]\n"), "a\n");
}

#[test]
fn test_reading_elements() {
    assert_eq!(
        run("let xs be [10, 20, 30]\nshow xs[0]\nshow xs[2]\nlet i be 1\nshow xs[i]\nshow xs[i + 1]\n"),
        "10\n30\n20\n30\n"
    );
    assert_eq!(run("show [[1, 2], [3, 4]][1][0]\n"), "3\n");
    assert_eq!(run("let m be [[1, 2], [3, 4]]\nshow m[0]\n"), "[1, 2]\n");
}

#[test]
fn test_changing_elements() {
    assert_eq!(
        run("var xs be [1, 2, 3]\nset xs[1] to 20\nset xs[2] to xs[0] + xs[1]\nshow xs\n"),
        "[1, 20, 21]\n"
    );
    assert_eq!(
        run("var m be [[1, 2], [3, 4]]\nset m[1][0] to 30\nshow m\n"),
        "[[1, 2], [30, 4]]\n"
    );
    assert_eq!(
        run("var m be [[1, 2], [3, 4]]\nset m[0] to [7, 8]\nshow m\n"),
        "[[7, 8], [3, 4]]\n"
    );
    assert_eq!(
        run("var xs be [1, 2]\nset xs to [3, 4]\nshow xs\n"),
        "[3, 4]\n"
    );
}

#[test]
fn test_index_is_evaluated_before_the_value() {
    let source = "\
define function tick(n: i32) returns i32:
    show n
    return n
var xs be [0, 0, 0]
set xs[tick(1)] to tick(2)
";

    assert_eq!(run(source), "1\n2\n");
}

#[test]
fn test_assigning_an_array_copies_it() {
    assert_eq!(
        run("var a be [1, 2, 3]\nvar b be a\nset b[0] to 99\nshow a\nshow b\n"),
        "[1, 2, 3]\n[99, 2, 3]\n"
    );
    assert_eq!(
        run("var a be [1, 2, 3]\nlet b be a\nset a[0] to 99\nshow a\nshow b\n"),
        "[99, 2, 3]\n[1, 2, 3]\n"
    );
}

#[test]
fn test_a_row_taken_from_a_matrix_is_a_copy() {
    assert_eq!(
        run("var m be [[1, 2], [3, 4]]\nvar row be m[0]\nset row[0] to 99\nshow m\nshow row\n"),
        "[[1, 2], [3, 4]]\n[99, 2]\n"
    );
}

#[test]
fn test_a_function_gets_a_copy_and_can_return_a_changed_one() {
    let source = "\
define function with_first(xs: Array[i32, 3], v: i32) returns Array[i32, 3]:
    var copy be xs
    set copy[0] to v
    return copy
let a be [1, 2, 3]
let b be with_first(a, 9)
show a
show b
";

    assert_eq!(run(source), "[1, 2, 3]\n[9, 2, 3]\n");
}

#[test]
fn test_repeating_over_an_array() {
    assert_eq!(
        run("repeat for each x in [3, 1, 2]:\n    show x\n"),
        "3\n1\n2\n"
    );
    assert_eq!(
        run("repeat for each row in [[1, 2], [3, 4]]:\n    show row\n"),
        "[1, 2]\n[3, 4]\n"
    );
    assert_eq!(
        run("var total be 0\nrepeat for each x in [1, 2, 3, 4]:\n    set total to total + x\nshow total\n"),
        "10\n"
    );
}

#[test]
fn test_changing_an_array_inside_its_own_loop_does_not_change_the_loop() {
    assert_eq!(
        run("var xs be [1, 2, 3]\nrepeat for each x in xs:\n    set xs[2] to 0\n    show x\nshow xs\n"),
        "1\n2\n3\n[1, 2, 0]\n"
    );
}

#[test]
fn test_length() {
    assert_eq!(run("show length([1, 2, 3])\n"), "3\n");
    assert_eq!(run("show length([[1, 2]])\n"), "1\n");
    assert_eq!(
        run("let xs be [5, 6, 7]\nrepeat for each i in 0..length(xs):\n    show xs[i]\n"),
        "5\n6\n7\n"
    );
}

#[test]
fn test_a_program_function_hides_length() {
    assert_eq!(
        run("define function length(a: i32) returns i32:\n    return a * 2\nshow length(4)\n"),
        "8\n"
    );
}

#[test]
fn test_array_equality() {
    assert_eq!(run("show [1, 2] is equal to [1, 2]\n"), "true\n");
    assert_eq!(run("show [1, 2] is equal to [1, 3]\n"), "false\n");
    assert_eq!(run("show [1, 2] is not equal to [1, 3]\n"), "true\n");
    assert_eq!(run("show [[1], [2]] is equal to [[1], [2]]\n"), "true\n");
    assert_eq!(run("show [0.0 / 0.0] is equal to [0.0 / 0.0]\n"), "false\n");
}

#[test]
fn test_arrays_in_functions() {
    let source = "\
define function sum(xs: Array[i32, 4]) returns i32:
    var total be 0
    repeat for each x in xs:
        set total to total + x
    return total
show sum([1, 2, 3, 4])
";

    assert_eq!(run(source), "10\n");
}

#[test]
fn test_index_out_of_bounds_when_reading() {
    let (output, error) = run_failing("let xs be [1, 2, 3]\nshow 1\nlet i be 3\nshow xs[i]\n");

    assert_eq!(output, "1\n");
    assert_eq!(
        error.kind,
        RuntimeErrorKind::IndexOutOfBounds {
            index: 3,
            length: 3
        }
    );
    assert_eq!(error.span.start.line, 4);
    assert_eq!(error.span.start.column, 6);
}

#[test]
fn test_negative_index() {
    assert_eq!(
        error_kind("let xs be [1, 2]\nlet i be 0 - 1\nshow xs[i]\n"),
        RuntimeErrorKind::IndexOutOfBounds {
            index: -1,
            length: 2
        }
    );
}

#[test]
fn test_index_out_of_bounds_when_changing() {
    assert_eq!(
        error_kind("var xs be [1, 2]\nlet i be 2\nset xs[i] to 5\n"),
        RuntimeErrorKind::IndexOutOfBounds {
            index: 2,
            length: 2
        }
    );
    assert_eq!(
        error_kind("var m be [[1, 2], [3, 4]]\nlet j be 2\nset m[0][j] to 1\n"),
        RuntimeErrorKind::IndexOutOfBounds {
            index: 2,
            length: 2
        }
    );
    assert_eq!(
        error_kind("var m be [[1, 2], [3, 4]]\nlet i be 5\nset m[i][0] to 1\n"),
        RuntimeErrorKind::IndexOutOfBounds {
            index: 5,
            length: 2
        }
    );
}

#[test]
fn test_a_failed_change_leaves_the_array_untouched() {
    let (output, _) = run_failing("var xs be [1, 2]\nlet i be 2\nshow xs\nset xs[i] to 5\n");

    assert_eq!(output, "[1, 2]\n");
}

#[test]
fn test_many_element_changes() {
    assert_eq!(
        run("var xs be [0, 0, 0]\nrepeat for each i in 0..100000:\n    set xs[0] to xs[0] + 1\nshow xs\n"),
        "[100000, 0, 0]\n"
    );
}

#[test]
fn test_a_range_is_not_built_in_memory() {
    // Visiting 2 billion numbers would not fit in memory if the range were stored.
    let source = "\
define function first_three() returns i32:
    repeat for each i in 0..2000000000:
        when i is equal to 3:
            return i
    return -1
show first_three()
";

    assert_eq!(run(source), "3\n");
}

// ----------------------------------------------------------
// Whole programs
// ----------------------------------------------------------

// These are written out here instead of read from examples/, so editing an
// example program never breaks a test.

#[test]
fn test_program_hello() {
    let source = "# The first MeliLang program\nshow \"Hello, MeliLang!\"\n\nlet name be \"Meli\"\nshow name\n";

    assert_eq!(run(source), "Hello, MeliLang!\nMeli\n");
}

#[test]
fn test_program_factorial_table() {
    let source = format!("{FACTORIAL}repeat for each i in 1..8:\n    show factorial(i)\n");

    assert_eq!(run(&source), "1\n2\n6\n24\n120\n720\n5040\n");
}

#[test]
fn test_program_fizzbuzz() {
    let source = "\
repeat for each n in 1..16:
    when n % 15 is equal to 0:
        show \"FizzBuzz\"
    otherwise when n % 3 is equal to 0:
        show \"Fizz\"
    otherwise when n % 5 is equal to 0:
        show \"Buzz\"
    otherwise:
        show n
";
    let expected: Vec<String> = (1..16)
        .map(|n| match (n % 3, n % 5) {
            (0, 0) => "FizzBuzz".to_string(),
            (0, _) => "Fizz".to_string(),
            (_, 0) => "Buzz".to_string(),
            _ => n.to_string(),
        })
        .collect();

    assert_eq!(run(source), expected.join("\n") + "\n");
}

#[test]
fn test_program_training_matches_the_same_math_in_rust() {
    let source = "\
define EPOCHS as 20
define LEARNING_RATE as 0.1

define function loss(w: f32) returns f32:
    return (w - 3.0) * (w - 3.0)

define function gradient(w: f32) returns f32:
    return 2.0 * (w - 3.0)

var weight: f32 be 0.0

repeat for each epoch in 1..EPOCHS + 1:
    set weight to weight - LEARNING_RATE * gradient(weight)
    when epoch % 5 is equal to 0:
        show epoch
        show weight
        show loss(weight)
";

    // The same steps in Rust, with the same f32 operations in the same order.
    let mut weight = 0.0_f32;
    let mut expected = String::new();

    for epoch in 1..=20 {
        weight -= 0.1_f32 * (2.0_f32 * (weight - 3.0_f32));

        if epoch % 5 == 0 {
            let loss = (weight - 3.0_f32) * (weight - 3.0_f32);

            expected.push_str(&format!("{epoch}\n{weight}\n{loss}\n"));
        }
    }

    assert_eq!(run(source), expected);
}

#[test]
fn test_program_bubble_sort() {
    let source = "\
var numbers: Array[i32, 5] be [5, 2, 9, 1, 7]

repeat for each pass in 0..length(numbers) - 1:
    repeat for each i in 0..length(numbers) - 1 - pass:
        when numbers[i] is greater than numbers[i + 1]:
            let temp be numbers[i]
            set numbers[i] to numbers[i + 1]
            set numbers[i + 1] to temp

show numbers
";

    assert_eq!(run(source), "[1, 2, 5, 7, 9]\n");
}

#[test]
fn test_program_matrix_transpose() {
    let source = "\
let a be [[1, 2, 3], [4, 5, 6]]
var t be [[0, 0], [0, 0], [0, 0]]

repeat for each r in 0..2:
    repeat for each c in 0..3:
        set t[c][r] to a[r][c]

show t
";

    assert_eq!(run(source), "[[1, 4], [2, 5], [3, 6]]\n");
}

// ----------------------------------------------------------
// Tensors
// ----------------------------------------------------------

const A23: &str = "let a: Tensor[f32, 2, 3] be [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]]\n";
const B32: &str = "let b: Tensor[f32, 3, 2] be [[1.0, 0.0], [0.0, 1.0], [2.0, 2.0]]\n";

#[test]
fn test_show_tensor() {
    assert_eq!(
        run(&format!("{A23}show a\n")),
        "[[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]]\n"
    );
    assert_eq!(
        run("let v: Tensor[f32, 2] be [0.5, 1.0]\nshow v\n"),
        "[0.5, 1.0]\n"
    );
}

#[test]
fn test_tensor_elementwise_arithmetic() {
    assert_eq!(
        run(&format!("{A23}show a + a\n")),
        "[[2.0, 4.0, 6.0], [8.0, 10.0, 12.0]]\n"
    );
    assert_eq!(
        run(&format!("{A23}show a - a\n")),
        "[[0.0, 0.0, 0.0], [0.0, 0.0, 0.0]]\n"
    );
    assert_eq!(
        run(&format!("{A23}show a * a\n")),
        "[[1.0, 4.0, 9.0], [16.0, 25.0, 36.0]]\n"
    );
    assert_eq!(
        run(&format!("{A23}show a / a\n")),
        "[[1.0, 1.0, 1.0], [1.0, 1.0, 1.0]]\n"
    );
    assert_eq!(
        run(&format!("{A23}show -a\n")),
        "[[-1.0, -2.0, -3.0], [-4.0, -5.0, -6.0]]\n"
    );
}

#[test]
fn test_tensor_scalar_arithmetic() {
    assert_eq!(
        run(&format!("{A23}show a * 2.0\n")),
        "[[2.0, 4.0, 6.0], [8.0, 10.0, 12.0]]\n"
    );
    assert_eq!(
        run(&format!("{A23}show 10.0 - a\n")),
        "[[9.0, 8.0, 7.0], [6.0, 5.0, 4.0]]\n"
    );
    assert_eq!(
        run(&format!("{A23}show a / 2.0\n")),
        "[[0.5, 1.0, 1.5], [2.0, 2.5, 3.0]]\n"
    );
    // The scalar is the left operand: the order matters.
    assert_eq!(
        run("let v: Tensor[f32, 2] be [2.0, 4.0]\nshow 1.0 / v\n"),
        "[0.5, 0.25]\n"
    );
}

#[test]
fn test_tensor_division_by_zero_follows_ieee() {
    assert_eq!(
        run("let v: Tensor[f32, 2] be [1.0, -1.0]\nshow v / 0.0\n"),
        "[inf, -inf]\n"
    );
}

#[test]
fn test_matrix_multiply() {
    assert_eq!(
        run(&format!("{A23}{B32}show a @ b\n")),
        "[[7.0, 8.0], [16.0, 17.0]]\n"
    );
    assert_eq!(
        run(&format!("{A23}{B32}show b @ a\n")),
        "[[1.0, 2.0, 3.0], [4.0, 5.0, 6.0], [10.0, 14.0, 18.0]]\n"
    );
}

#[test]
fn test_matrix_multiply_identity() {
    let source = format!(
        "{A23}let i: Tensor[f32, 3, 3] be [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]\nshow a @ i is equal to a\n"
    );

    assert_eq!(run(&source), "true\n");
}

#[test]
fn test_matrix_multiply_chain_is_left_associative() {
    let source = format!("{A23}{B32}show a @ b @ a\n");

    assert_eq!(run(&source), "[[39.0, 54.0, 69.0], [84.0, 117.0, 150.0]]\n");
}

#[test]
fn test_matrix_multiply_single_column_and_row() {
    let source = "\
let x: Tensor[f32, 1, 3] be [[1.0, 2.0, 3.0]]
let y: Tensor[f32, 3, 1] be [[4.0], [5.0], [6.0]]
show x @ y
show y @ x
";

    assert_eq!(
        run(source),
        "[[32.0]]\n[[4.0, 8.0, 12.0], [5.0, 10.0, 15.0], [6.0, 12.0, 18.0]]\n"
    );
}

#[test]
fn test_tensor_indexing_and_length() {
    assert_eq!(run(&format!("{A23}show a[1]\n")), "[4.0, 5.0, 6.0]\n");
    assert_eq!(run(&format!("{A23}show a[1][2]\n")), "6.0\n");
    assert_eq!(
        run(&format!("{A23}show length(a)\nshow length(a[0])\n")),
        "2\n3\n"
    );
}

#[test]
fn test_tensor_index_out_of_bounds_at_runtime() {
    let source = format!("{A23}let i be 5 - 2\nshow a[i]\n");

    assert!(matches!(
        error_kind(&source),
        RuntimeErrorKind::IndexOutOfBounds {
            index: 3,
            length: 2
        }
    ));
}

#[test]
fn test_tensor_has_value_semantics() {
    let source = "\
var a: Tensor[f32, 2, 2] be [[1.0, 2.0], [3.0, 4.0]]
var b: Tensor[f32, 2, 2] be a
set b[0][0] to 9.0
set a[1] to [0.0, 0.0]
show a
show b
";

    assert_eq!(
        run(source),
        "[[1.0, 2.0], [0.0, 0.0]]\n[[9.0, 2.0], [3.0, 4.0]]\n"
    );
}

#[test]
fn test_tensor_passed_to_a_function_is_copied() {
    let source = "\
define function zero_first(t: Tensor[f32, 2]) returns Tensor[f32, 2]:
    var copy be t
    set copy[0] to 0.0
    return copy

let v: Tensor[f32, 2] be [1.0, 2.0]
show zero_first(v)
show v
";

    assert_eq!(run(source), "[0.0, 2.0]\n[1.0, 2.0]\n");
}

#[test]
fn test_tensor_equality() {
    assert_eq!(
        run(&format!(
            "{A23}show a is equal to a\nshow a is not equal to a * 2.0\n"
        )),
        "true\ntrue\n"
    );
}

#[test]
fn test_tensor_iteration_gives_rows_then_numbers() {
    let source = format!(
        "{A23}var total be 0.0\nrepeat for each row in a:\n    repeat for each x in row:\n        set total to total + x\nshow total\n"
    );

    assert_eq!(run(&source), "21.0\n");
}

#[test]
fn test_program_linear_layer() {
    // y = x @ w + b for a batch of two inputs.
    let source = "\
let x: Tensor[f32, 2, 3] be [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]]
let w: Tensor[f32, 3, 2] be [[0.5, -1.0], [0.0, 1.0], [1.0, 0.5]]
let bias: Tensor[f32, 2, 2] be [[0.1, 0.1], [0.1, 0.1]]

define function layer(input: Tensor[f32, 2, 3], weights: Tensor[f32, 3, 2], offset: Tensor[f32, 2, 2]) returns Tensor[f32, 2, 2]:
    return input @ weights + offset

show layer(x, w, bias)
";

    assert_eq!(run(source), "[[3.6, 2.6], [8.1, 4.1]]\n");
}

// ----------------------------------------------------------
// ML built-ins: zeros, ones, transpose, sum, relu, exp
// ----------------------------------------------------------

#[test]
fn test_zeros_and_ones() {
    assert_eq!(
        run("show zeros(2, 3)\n"),
        "[[0.0, 0.0, 0.0], [0.0, 0.0, 0.0]]\n"
    );
    assert_eq!(run("show ones(2)\n"), "[1.0, 1.0]\n");
    assert_eq!(
        run("show ones(2, 1, 2)\n"),
        "[[[1.0, 1.0]], [[1.0, 1.0]]]\n"
    );
    assert_eq!(
        run("show length(zeros(5, 2))\nshow length(zeros(5, 2)[0])\n"),
        "5\n2\n"
    );
}

#[test]
fn test_zeros_is_a_fresh_value_each_time() {
    let source = "\
var a: Tensor[f32, 2] be zeros(2)
var b: Tensor[f32, 2] be zeros(2)
set a[0] to 5.0
show a
show b
";

    assert_eq!(run(source), "[5.0, 0.0]\n[0.0, 0.0]\n");
}

#[test]
fn test_zeros_up_to_the_size_limit_runs() {
    assert_eq!(run("show sum(ones(1024, 1024))\n"), "1048576.0\n");
}

#[test]
fn test_transpose() {
    assert_eq!(
        run(&format!("{A23}show transpose(a)\n")),
        "[[1.0, 4.0], [2.0, 5.0], [3.0, 6.0]]\n"
    );
    assert_eq!(
        run("show transpose(ones(1, 3))\n"),
        "[[1.0], [1.0], [1.0]]\n"
    );
    // Transposing twice gives the original back.
    assert_eq!(
        run(&format!(
            "{A23}show transpose(transpose(a)) is equal to a\n"
        )),
        "true\n"
    );
}

#[test]
fn test_transpose_in_a_matrix_product() {
    // a @ a^T for a 2x3 matrix is 2x2: [[14, 32], [32, 77]].
    assert_eq!(
        run(&format!("{A23}show a @ transpose(a)\n")),
        "[[14.0, 32.0], [32.0, 77.0]]\n"
    );
}

#[test]
fn test_sum() {
    assert_eq!(run(&format!("{A23}show sum(a)\n")), "21.0\n");
    assert_eq!(run("show sum(ones(2, 3, 4))\n"), "24.0\n");
    assert_eq!(run("show sum(zeros(3))\n"), "0.0\n");
    assert_eq!(
        run("let v: Tensor[f32, 3] be [0.5, -1.5, 2.0]\nshow sum(v)\n"),
        "1.0\n"
    );
}

#[test]
fn test_relu() {
    assert_eq!(
        run("show relu(-2.5)\nshow relu(3.0)\nshow relu(0.0)\n"),
        "0.0\n3.0\n0.0\n"
    );
    assert_eq!(
        run("let v: Tensor[f32, 2, 2] be [[-1.0, 2.0], [0.5, -0.5]]\nshow relu(v)\n"),
        "[[0.0, 2.0], [0.5, 0.0]]\n"
    );
}

#[test]
fn test_relu_keeps_nan() {
    assert_eq!(run("let nan be 0.0 / 0.0\nshow relu(nan)\n"), "NaN\n");
}

#[test]
fn test_exp() {
    assert_eq!(run("show exp(0.0)\n"), "1.0\n");
    assert_eq!(run("show exp(zeros(2))\n"), "[1.0, 1.0]\n");
    assert_eq!(run("show exp(1000.0)\n"), "inf\n");
    assert_eq!(run("show exp(-1000.0)\n"), "0.0\n");
}

#[test]
fn test_builtins_are_not_changed_by_hiding_in_another_scope() {
    let source = "\
define function sum(a: i32, b: i32) returns i32:
    return a + b

show sum(1, 2)
show relu(-1.0)
";

    assert_eq!(run(source), "3\n0.0\n");
}

#[test]
fn test_program_softmax() {
    let source = "\
define function softmax(scores: Tensor[f32, 1, 3]) returns Tensor[f32, 1, 3]:
    let e be exp(scores)
    return e / sum(e)

let p: Tensor[f32, 1, 3] be softmax([[0.0, 0.0, 0.0]])
show sum(p) is greater than 0.999
show p[0][0] is equal to p[0][1]
";

    assert_eq!(run(source), "true\ntrue\n");
}

#[test]
fn test_program_two_layer_network() {
    let source = "\
let x: Tensor[f32, 1, 3] be [[1.0, 2.0, 3.0]]
let w1: Tensor[f32, 3, 2] be [[0.5, -1.0], [0.25, 1.0], [-0.5, 0.5]]
let w2: Tensor[f32, 2, 1] be [[2.0], [1.0]]

let hidden be relu(x @ w1 + zeros(1, 2))
show hidden
show hidden @ w2
";

    assert_eq!(run(source), "[[0.0, 2.5]]\n[[2.5]]\n");
}