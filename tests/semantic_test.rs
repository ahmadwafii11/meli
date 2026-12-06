use melilang::parser::parse;
use melilang::semantic::{analyze, SemanticError, SemanticErrorKind};

fn run(source: &str) -> Result<(), Vec<SemanticError>> {
    let program = parse(source).unwrap_or_else(|e| panic!("parse failed for {source:?}: {e}"));

    analyze(&program)
}

fn ok(source: &str) {
    if let Err(errors) = run(source) {
        panic!("expected no errors for {source:?}, got {errors:?}");
    }
}

fn kinds(source: &str) -> Vec<SemanticErrorKind> {
    match run(source) {
        Ok(()) => panic!("expected semantic errors for {source:?}"),
        Err(errors) => errors.into_iter().map(|e| e.kind).collect(),
    }
}

fn undefined(name: &str) -> SemanticErrorKind {
    SemanticErrorKind::UndefinedName {
        name: name.to_string(),
    }
}

// ----------------------------------------------------------
// Names
// ----------------------------------------------------------

#[test]
fn test_valid_program() {
    ok("let x be 1\nvar y be x + 2\nset y to y * 2\nshow y\n");
}

#[test]
fn test_empty_program() {
    ok("");
}

#[test]
fn test_undefined_name() {
    assert_eq!(kinds("show x\n"), vec![undefined("x")]);
    assert_eq!(
        kinds("let a be b + c\n"),
        vec![undefined("b"), undefined("c")]
    );
}

#[test]
fn test_name_is_not_visible_before_its_declaration() {
    assert_eq!(kinds("show x\nlet x be 1\n"), vec![undefined("x")]);
}

#[test]
fn test_value_cannot_see_the_name_being_declared() {
    assert_eq!(kinds("let x be x\n"), vec![undefined("x")]);
    assert_eq!(kinds("var n be n + 1\n"), vec![undefined("n")]);
}

#[test]
fn test_undefined_name_in_all_expression_forms() {
    assert_eq!(
        kinds("show [a, -b, (c), d..e, not f]\n"),
        ["a", "b", "c", "d", "e", "f"].map(undefined).to_vec()
    );
}

#[test]
fn test_undefined_name_in_conditions_and_loops() {
    assert_eq!(
        kinds("when a:\n    show 1\notherwise when b:\n    show 2\n"),
        vec![undefined("a"), undefined("b")]
    );
    assert_eq!(kinds("repeat while a:\n    show 1\n"), vec![undefined("a")]);
    assert_eq!(
        kinds("repeat for each i in xs:\n    show i\n"),
        vec![undefined("xs")]
    );
}

#[test]
fn test_error_position_is_the_identifier() {
    let errors = run("let a be 1\nshow  b\n").unwrap_err();

    assert_eq!(errors[0].span.start.line, 2);
    assert_eq!(errors[0].span.start.column, 7);
    assert_eq!(
        errors[0].to_string(),
        "undefined name `b` at line 2, column 7"
    );
}

// ----------------------------------------------------------
// Declarations and scopes
// ----------------------------------------------------------

#[test]
fn test_redeclaration_in_same_scope() {
    let errors = kinds("let x be 1\nlet x be 2\n");

    assert!(matches!(
        &errors[..],
        [SemanticErrorKind::AlreadyDeclared { name, previous }]
            if name == "x" && previous.start.line == 1
    ));
}

#[test]
fn test_redeclaration_across_declaration_kinds() {
    for source in [
        "let x be 1\nvar x be 2\n",
        "define X as 1\nlet X be 2\n",
        "let f be 1\ndefine function f():\n    return 1\n",
    ] {
        assert!(
            matches!(
                kinds(source)[..],
                [SemanticErrorKind::AlreadyDeclared { .. }]
            ),
            "source: {source:?}"
        );
    }
}

#[test]
fn test_shadowing_an_outer_name_is_allowed() {
    ok("let x be 1\nwhen true:\n    let x be 2\n    show x\nshow x\n");
}

#[test]
fn test_block_names_do_not_leak() {
    assert_eq!(
        kinds("when true:\n    let inner be 1\nshow inner\n"),
        vec![undefined("inner")]
    );
}

#[test]
fn test_each_branch_has_its_own_scope() {
    ok("when true:\n    let a be 1\notherwise:\n    let a be 2\n");
}

#[test]
fn test_loop_variable_is_scoped_to_the_loop() {
    ok("repeat for each i in 0..3:\n    show i\n");
    assert_eq!(
        kinds("repeat for each i in 0..3:\n    show i\nshow i\n"),
        vec![undefined("i")]
    );
}

#[test]
fn test_loop_body_cannot_redeclare_the_loop_variable() {
    assert!(matches!(
        kinds("repeat for each i in 0..3:\n    let i be 1\n")[..],
        [SemanticErrorKind::AlreadyDeclared { .. }]
    ));
}

#[test]
fn test_nested_loop_may_shadow_loop_variable() {
    ok("repeat for each i in 0..3:\n    repeat for each i in 0..3:\n        show i\n");
}

// ----------------------------------------------------------
// Mutability
// ----------------------------------------------------------

#[test]
fn test_assign_to_var_is_allowed() {
    ok("var x be 1\nset x to 2\n");
}

#[test]
fn test_assign_to_let_is_an_error() {
    assert_eq!(
        kinds("let x be 1\nset x to 2\n"),
        vec![SemanticErrorKind::AssignToImmutable {
            name: "x".to_string()
        }]
    );
}

#[test]
fn test_assign_to_constant_is_an_error() {
    assert_eq!(
        kinds("define MAX as 1\nset MAX to 2\n"),
        vec![SemanticErrorKind::AssignToConstant {
            name: "MAX".to_string()
        }]
    );
}

#[test]
fn test_assign_to_function_or_module_is_an_error() {
    let function = "define function f():\n    return 1\nset f to 2\n";
    let module = "use ml\nset ml to 2\n";

    for (source, name) in [(function, "f"), (module, "ml")] {
        assert_eq!(
            kinds(source),
            vec![SemanticErrorKind::AssignToNonVariable {
                name: name.to_string()
            }],
            "source: {source:?}"
        );
    }
}

#[test]
fn test_assign_to_undefined_name() {
    assert_eq!(kinds("set x to 1\n"), vec![undefined("x")]);
}

#[test]
fn test_assign_to_parameter_is_an_error() {
    assert_eq!(
        kinds("define function f(a: i32):\n    set a to 1\n"),
        vec![SemanticErrorKind::AssignToImmutable {
            name: "a".to_string()
        }]
    );
}

#[test]
fn test_assign_to_loop_variable_is_an_error() {
    assert!(matches!(
        kinds("repeat for each i in 0..3:\n    set i to 1\n")[..],
        [SemanticErrorKind::AssignToImmutable { .. }]
    ));
}

#[test]
fn test_assigned_value_is_checked_too() {
    assert_eq!(kinds("var x be 1\nset x to y\n"), vec![undefined("y")]);
}

#[test]
fn test_assign_to_var_from_inner_block() {
    ok("var n be 0\nrepeat while n is less than 3:\n    set n to n + 1\n");
}

// ----------------------------------------------------------
// Functions
// ----------------------------------------------------------

#[test]
fn test_function_with_parameters() {
    ok("define function add(a: i32, b: i32) returns i32:\n    return a + b\nshow add(1, 2)\n");
}

#[test]
fn test_function_can_be_called_before_its_definition() {
    ok("show f()\ndefine function f():\n    return 1\n");
}

#[test]
fn test_functions_can_call_each_other_in_any_order() {
    ok("define function a():\n    return b()\ndefine function b():\n    return 1\n");
}

#[test]
fn test_recursion() {
    ok("define function f(n: i32):\n    when n is greater than 0:\n        return f(n - 1)\n    return 0\n");
}

#[test]
fn test_duplicate_function() {
    assert!(matches!(
        kinds("define function f():\n    return 1\ndefine function f():\n    return 2\n")[..],
        [SemanticErrorKind::AlreadyDeclared { .. }]
    ));
}

#[test]
fn test_duplicate_parameter() {
    assert!(matches!(
        kinds("define function f(a: i32, a: i32):\n    return a\n")[..],
        [SemanticErrorKind::AlreadyDeclared { .. }]
    ));
}

#[test]
fn test_body_cannot_redeclare_a_parameter() {
    assert!(matches!(
        kinds("define function f(a: i32):\n    let a be 1\n")[..],
        [SemanticErrorKind::AlreadyDeclared { .. }]
    ));
}

#[test]
fn test_function_sees_global_constants() {
    ok("define LIMIT as 10\ndefine function f():\n    return LIMIT\n");
}

#[test]
fn test_function_cannot_see_global_variables() {
    assert_eq!(
        kinds("let x be 1\ndefine function f():\n    return x\n"),
        vec![SemanticErrorKind::OuterVariableInFunction {
            name: "x".to_string()
        }]
    );
    assert!(matches!(
        kinds("var x be 1\ndefine function f():\n    set x to 2\n")[..],
        [SemanticErrorKind::OuterVariableInFunction { .. }]
    ));
}

#[test]
fn test_local_name_shadows_global_variable_in_function() {
    ok("let x be 1\ndefine function f():\n    let x be 2\n    return x\n");
}

#[test]
fn test_function_locals_do_not_leak() {
    assert_eq!(
        kinds("define function f():\n    let local be 1\n    return local\nshow local\n"),
        vec![undefined("local")]
    );
}

#[test]
fn test_nested_block_in_function_sees_function_locals() {
    ok("define function f(n: i32):\n    let k be 1\n    when n is greater than k:\n        return k\n    return n\n");
}

#[test]
fn test_nested_function_cannot_see_enclosing_function_locals() {
    assert!(matches!(
        kinds(
            "define function outer():\n    let a be 1\n    define function inner():\n        return a\n    return inner()\n"
        )[..],
        [SemanticErrorKind::OuterVariableInFunction { .. }]
    ));
}

// ----------------------------------------------------------
// Return
// ----------------------------------------------------------

#[test]
fn test_return_outside_function() {
    assert_eq!(
        kinds("return 1\n"),
        vec![SemanticErrorKind::ReturnOutsideFunction]
    );
    assert_eq!(
        kinds("when true:\n    return\n"),
        vec![SemanticErrorKind::ReturnOutsideFunction]
    );
}

#[test]
fn test_return_inside_nested_blocks_of_a_function() {
    ok("define function f():\n    repeat while true:\n        when true:\n            return 1\n");
}

#[test]
fn test_return_after_a_function_is_outside_again() {
    assert_eq!(
        kinds("define function f():\n    return 1\nreturn 2\n"),
        vec![SemanticErrorKind::ReturnOutsideFunction]
    );
}

// ----------------------------------------------------------
// Calls
// ----------------------------------------------------------

#[test]
fn test_call_of_undefined_function() {
    assert_eq!(kinds("show step(1)\n"), vec![undefined("step")]);
}

#[test]
fn test_call_of_a_variable_is_an_error() {
    assert_eq!(
        kinds("let x be 1\nshow x(2)\n"),
        vec![SemanticErrorKind::NotCallable {
            name: "x".to_string()
        }]
    );
    assert!(matches!(
        kinds("define A as 1\nshow A()\n")[..],
        [SemanticErrorKind::NotCallable { .. }]
    ));
    assert!(matches!(
        kinds("use ml\nshow ml()\n")[..],
        [SemanticErrorKind::NotCallable { .. }]
    ));
}

#[test]
fn test_wrong_argument_count() {
    let source = "define function add(a: i32, b: i32):\n    return a + b\n";

    for call in ["add()", "add(1)", "add(1, 2, 3)"] {
        let errors = kinds(&format!("{source}show {call}\n"));

        assert!(
            matches!(
                &errors[..],
                [SemanticErrorKind::WrongArgumentCount { name, expected: 2, .. }] if name == "add"
            ),
            "call: {call}"
        );
    }
}

#[test]
fn test_arguments_are_checked_even_when_the_call_is_wrong() {
    assert_eq!(
        kinds("define function f():\n    return 1\nshow f(a)\n")
            .into_iter()
            .filter(|k| matches!(k, SemanticErrorKind::UndefinedName { .. }))
            .count(),
        1
    );
}

#[test]
fn test_chained_call_checks_inner_callee() {
    assert_eq!(kinds("show f(1)(2)\n"), vec![undefined("f")]);
}

#[test]
fn test_function_used_as_a_value_is_allowed_for_now() {
    // Whether a function may be a value is a question for the type checker.
    ok("define function f():\n    return 1\nlet g be f\n");
}

// ----------------------------------------------------------
// Imports
// ----------------------------------------------------------

#[test]
fn test_use_declares_the_module_name() {
    ok("use ml\nshow ml\n");
    ok("use ml.layers\nshow ml\n");
}

#[test]
fn test_only_the_first_segment_is_declared() {
    assert_eq!(
        kinds("use ml.layers\nshow layers\n"),
        vec![undefined("layers")]
    );
}

#[test]
fn test_importing_twice_is_harmless() {
    ok("use ml\nuse ml\nuse ml.layers\n");
}

#[test]
fn test_import_conflicting_with_another_name() {
    assert!(matches!(
        kinds("let ml be 1\nuse ml\n")[..],
        [SemanticErrorKind::AlreadyDeclared { .. }]
    ));
}

#[test]
fn test_module_is_visible_inside_functions() {
    ok("use ml\ndefine function f():\n    return ml\n");
}

// ----------------------------------------------------------
// Several errors
// ----------------------------------------------------------

#[test]
fn test_all_errors_are_reported_in_source_order() {
    let errors = run("show a\nlet x be 1\nset x to 2\nreturn 1\nshow b\n").unwrap_err();
    let lines: Vec<usize> = errors.iter().map(|e| e.span.start.line).collect();

    assert_eq!(lines, vec![1, 3, 4, 5]);
    assert_eq!(errors.len(), 4);
}

#[test]
fn test_analysis_continues_after_an_error_in_a_declaration() {
    // `x` is still declared after its value failed, so `show x` is not a second error.
    assert_eq!(
        kinds("let x be missing\nshow x\n"),
        vec![undefined("missing")]
    );
}

#[test]
fn test_realistic_program() {
    ok("\
use ml
define EPOCHS as 100
let learning_rate: f32 be 0.001
var loss: f32 be 1.0

define function accuracy(correct: i32, total: i32) returns f32:
    when total is equal to 0:
        return 0.0
    return correct / total

repeat for each epoch in 0..EPOCHS:
    set loss to loss - learning_rate
    when loss is less than 0.01:
        show accuracy(epoch, EPOCHS)
    otherwise:
        show loss
");
}

// ----------------------------------------------------------
// Arrays and `length`
// ----------------------------------------------------------

#[test]
fn test_index_expression_names_are_checked() {
    assert_eq!(kinds("show xs[0]\n"), vec![undefined("xs")]);
    assert_eq!(kinds("let xs be [1]\nshow xs[i]\n"), vec![undefined("i")]);
    assert_eq!(kinds("show a[b]\n"), vec![undefined("a"), undefined("b")]);
}

#[test]
fn test_assigning_to_an_element_needs_var() {
    ok("var xs be [1, 2]\nset xs[0] to 5\n");
    assert_eq!(
        kinds("let xs be [1, 2]\nset xs[0] to 5\n"),
        vec![SemanticErrorKind::AssignToImmutable {
            name: "xs".to_string()
        }]
    );
    assert_eq!(
        kinds("define XS as [1, 2]\nset XS[0] to 5\n"),
        vec![SemanticErrorKind::AssignToConstant {
            name: "XS".to_string()
        }]
    );
}

#[test]
fn test_a_parameter_array_cannot_be_changed() {
    assert_eq!(
        kinds("define function f(xs: Array[i32, 2]):\n    set xs[0] to 1\n"),
        vec![SemanticErrorKind::AssignToImmutable {
            name: "xs".to_string()
        }]
    );
}

#[test]
fn test_element_assignment_checks_every_name() {
    assert_eq!(
        kinds("var xs be [1]\nset xs[i] to j\n"),
        vec![undefined("i"), undefined("j")]
    );
    assert_eq!(kinds("set ys[0] to 1\n"), vec![undefined("ys")]);
}

#[test]
fn test_function_cannot_change_a_global_array() {
    assert!(matches!(
        kinds("var xs be [1]\ndefine function f():\n    set xs[0] to 2\n")[..],
        [SemanticErrorKind::OuterVariableInFunction { .. }]
    ));
}

#[test]
fn test_length_is_always_available() {
    ok("let xs be [1, 2]\nshow length(xs)\n");
    ok("define function f() returns i32:\n    return length([1])\n");
}

#[test]
fn test_length_checks_its_argument_count() {
    for call in ["length()", "length([1], [2])"] {
        let errors = kinds(&format!("show {call}\n"));

        assert!(
            matches!(
                &errors[..],
                [SemanticErrorKind::WrongArgumentCount { name, expected: 1, .. }] if name == "length"
            ),
            "call: {call}"
        );
    }
}

#[test]
fn test_a_program_may_hide_length() {
    ok("define function length(a: i32) returns i32:\n    return a\nshow length(1)\n");
    ok("let length be 3\nshow length\n");
    assert_eq!(
        kinds("let length be 3\nshow length(1)\n"),
        vec![SemanticErrorKind::NotCallable {
            name: "length".to_string()
        }]
    );
}

#[test]
fn test_assigning_to_length_is_an_error() {
    assert_eq!(
        kinds("set length to 3\n"),
        vec![SemanticErrorKind::AssignToNonVariable {
            name: "length".to_string()
        }]
    );
}