// `match` and destructuring for tuples and structs, and patterns inside `some`, `ok`, `fail`.

mod common;

use common::{err_kind, tree};
use melilang::driver::{run_source, RunError};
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
    analyze(&parse(source).unwrap())
        .unwrap_err()
        .into_iter()
        .map(|error| error.kind)
        .collect()
}

fn type_errors(source: &str) -> Vec<SemanticErrorKind> {
    check(&parse(source).unwrap())
        .unwrap_err()
        .into_iter()
        .map(|error| error.kind)
        .collect()
}

fn type_ok(source: &str) {
    if let Err(errors) = check(&parse(source).unwrap()) {
        panic!("unexpected errors {errors:?}\nsource: {source:?}");
    }
}

const POINT: &str = "define struct Point:\n    x: f32\n    y: f32\n\n";

fn with_point(rest: &str) -> String {
    format!("{POINT}{rest}")
}

// ----------------------------------------------------------
// Syntax
// ----------------------------------------------------------

#[test]
fn test_parse_a_tuple_pattern() {
    assert_eq!(
        tree("match t:\n    case (a, _):\n        show a\n"),
        "(match t (case (a, _) (block (show a))))"
    );
}

#[test]
fn test_parse_a_nested_tuple_pattern() {
    assert_eq!(
        tree("match t:\n    case (x, (y, _)):\n        show x\n"),
        "(match t (case (x, (y, _)) (block (show x))))"
    );
}

#[test]
fn test_parse_a_struct_pattern() {
    assert_eq!(
        tree("match p:\n    case Point(x: a, y: _):\n        show a\n"),
        "(match p (case Point(x: a, y: _) (block (show a))))"
    );
}

#[test]
fn test_parse_patterns_inside_some_ok_and_fail() {
    assert_eq!(
        tree("match o:\n    case some((a, b)):\n        show a\n    case none:\n        show 0\n"),
        "(match o (case some((a, b)) (block (show a))) (case none (block (show 0))))"
    );
    assert_eq!(
        tree("match r:\n    case ok(Point(x: a)):\n        show a\n    case fail(m):\n        show m\n"),
        "(match r (case ok(Point(x: a)) (block (show a))) (case fail(m) (block (show m))))"
    );
}

#[test]
fn test_parse_a_destructuring_declaration() {
    assert_eq!(tree("let (a, b) be pair\n"), "(let-pattern (a, b) pair)");
    assert_eq!(tree("var (a, b) be pair\n"), "(var-pattern (a, b) pair)");
    assert_eq!(
        tree("let Point(x: a, y: b) be p\n"),
        "(let-pattern Point(x: a, y: b) p)"
    );
}

#[test]
fn test_parse_patterns_in_a_loop() {
    assert_eq!(
        tree("repeat for each (i, n) in enumerate(names):\n    show n\n"),
        "(for (i, n) (call enumerate names) (block (show n)))"
    );
    assert_eq!(
        tree("repeat for each Point(x: a) in points:\n    show a\n"),
        "(for Point(x: a) points (block (show a)))"
    );
}

#[test]
fn test_a_bare_name_is_not_a_case_pattern() {
    assert!(matches!(
        err_kind("match x:\n    case a:\n        show 1\n"),
        ParseErrorKind::InvalidPattern { .. }
    ));
}

#[test]
fn test_a_tuple_pattern_needs_two_parts() {
    assert!(matches!(
        err_kind("match x:\n    case (a):\n        show 1\n"),
        ParseErrorKind::TupleNeedsTwoElements
    ));
}

#[test]
fn test_a_struct_pattern_needs_a_field() {
    assert!(matches!(
        err_kind("match x:\n    case Point():\n        show 1\n"),
        ParseErrorKind::UnexpectedToken { .. }
    ));
}

#[test]
fn test_literals_are_not_patterns() {
    for source in [
        "match x:\n    case (1, a):\n        show 1\n",
        "match x:\n    case some(\"a\"):\n        show 1\n",
    ] {
        assert!(parse(source).is_err(), "source: {source:?}");
    }
}

// ----------------------------------------------------------
// Names
// ----------------------------------------------------------

#[test]
fn test_a_duplicate_name_in_a_pattern() {
    let errors = name_errors("let t be (1, 2)\nlet (a, a) be t\n");

    assert!(matches!(
        errors.as_slice(),
        [SemanticErrorKind::DuplicatePatternBinding { name }] if name == "a"
    ));
}

#[test]
fn test_a_struct_pattern_needs_a_struct() {
    let errors = name_errors("let t be (1, 2)\nmatch t:\n    case Nope(x: a):\n        show 1\n");

    assert!(matches!(
        errors.as_slice(),
        [SemanticErrorKind::UndefinedName { .. }]
    ));

    let errors = name_errors(
        "define function f() returns i32:\n    return 1\n\nlet t be (1, 2)\nmatch t:\n    case f(x: a):\n        show 1\n",
    );

    assert!(errors
        .iter()
        .any(|kind| matches!(kind, SemanticErrorKind::NotAStruct { .. })));
}

#[test]
fn test_pattern_names_are_visible_only_in_the_case() {
    let errors =
        name_errors("let t be (1, 2)\nmatch t:\n    case (a, b):\n        show a\nshow a\n");

    assert!(matches!(
        errors.as_slice(),
        [SemanticErrorKind::UndefinedName { .. }]
    ));
}

#[test]
fn test_destructured_names_are_declared_after() {
    assert!(analyze(&parse("let t be (1, 2)\nlet (a, b) be t\nshow a + b\n").unwrap()).is_ok());
}

#[test]
fn test_the_value_cannot_see_the_names_it_declares() {
    let errors = name_errors("let (a, b) be (a, 1)\n");

    assert!(matches!(
        errors.as_slice(),
        [SemanticErrorKind::UndefinedName { .. }]
    ));
}

#[test]
fn test_let_bindings_are_immutable_and_var_bindings_are_not() {
    assert!(!name_errors("let t be (1, 2)\nlet (a, b) be t\nset a to 3\n").is_empty());
    assert!(analyze(&parse("let t be (1, 2)\nvar (a, b) be t\nset a to 3\n").unwrap()).is_ok());
}

// ----------------------------------------------------------
// Types
// ----------------------------------------------------------

#[test]
fn test_bindings_get_the_types_of_the_parts() {
    type_ok("let t be (1, \"a\")\nlet (n, s) be t\nlet m: i32 be n\nlet u: String be s\n");
    type_ok(&with_point(
        "let p be Point(x: 1.0, y: 2.0)\nlet Point(x: a, y: b) be p\nlet c: f32 be a + b\n",
    ));
}

#[test]
fn test_a_wrong_use_of_a_bound_name() {
    let errors = type_errors("let t be (1, \"a\")\nlet (n, s) be t\nlet m: String be n\n");

    assert!(matches!(
        errors.as_slice(),
        [SemanticErrorKind::TypeMismatch { .. }]
    ));
}

#[test]
fn test_match_on_a_tuple() {
    type_ok("let t be (1, 2)\nmatch t:\n    case (a, b):\n        show a + b\n");
}

#[test]
fn test_match_on_a_struct() {
    type_ok(&with_point(
        "let p be Point(x: 1.0, y: 2.0)\nmatch p:\n    case Point(x: a):\n        show a\n",
    ));
}

#[test]
fn test_struct_fields_in_any_order_and_omitted() {
    type_ok(&with_point(
        "let p be Point(x: 1.0, y: 2.0)\nmatch p:\n    case Point(y: b, x: a):\n        show a + b\n",
    ));
}

#[test]
fn test_the_wrong_tuple_length() {
    let errors = type_errors("let t be (1, 2)\nlet (a, b, c) be t\n");

    assert!(matches!(
        errors.as_slice(),
        [SemanticErrorKind::PatternArityMismatch {
            expected: 2,
            found: 3
        }]
    ));
}

#[test]
fn test_a_tuple_pattern_on_a_non_tuple() {
    let errors = type_errors("let o be some(1)\nmatch o:\n    case (a, b):\n        show a\n    case _:\n        show 0\n");

    assert!(matches!(
        errors.as_slice(),
        [SemanticErrorKind::PatternTypeMismatch { .. }]
    ));
}

#[test]
fn test_a_struct_pattern_of_another_struct() {
    let errors = type_errors(&format!(
        "{POINT}define struct Size:\n    w: i32\n\nlet p be Point(x: 1.0, y: 2.0)\nmatch p:\n    case Size(w: a):\n        show a\n"
    ));

    assert!(errors
        .iter()
        .any(|kind| matches!(kind, SemanticErrorKind::StructPatternMismatch { name, .. } if name == "Size")));
}

#[test]
fn test_an_unknown_field_in_a_struct_pattern() {
    let errors = type_errors(&with_point(
        "let p be Point(x: 1.0, y: 2.0)\nlet Point(z: a) be p\n",
    ));

    assert!(matches!(
        errors.as_slice(),
        [SemanticErrorKind::UnknownField { .. }]
    ));
}

#[test]
fn test_a_repeated_field_in_a_struct_pattern() {
    let errors = type_errors(&with_point(
        "let p be Point(x: 1.0, y: 2.0)\nlet Point(x: a, x: b) be p\n",
    ));

    assert!(matches!(
        errors.as_slice(),
        [SemanticErrorKind::DuplicateFieldValue { .. }]
    ));
}

#[test]
fn test_a_match_on_a_number_is_still_not_allowed() {
    let errors = type_errors("match 5:\n    case _:\n        show 1\n");

    assert!(matches!(
        errors.as_slice(),
        [SemanticErrorKind::NotMatchable { found: Type::I32 }]
    ));
}

#[test]
fn test_a_destructuring_pattern_must_always_match() {
    for source in [
        "let o be some(1)\nlet some(x) be o\n",
        "let t be (some(1), 2)\nlet (some(x), y) be t\n",
    ] {
        let errors = type_errors(source);

        assert!(
            matches!(errors.as_slice(), [SemanticErrorKind::RefutablePattern]),
            "source: {source:?}"
        );
    }
}

#[test]
fn test_a_loop_pattern_must_always_match() {
    let errors = type_errors("let xs be [some(1)]\nrepeat for each some(x) in xs:\n    show x\n");

    assert!(matches!(
        errors.as_slice(),
        [SemanticErrorKind::RefutablePattern]
    ));
}

#[test]
fn test_a_loop_over_pairs() {
    type_ok("let names be [\"a\"]\nrepeat for each (i, n) in enumerate(names):\n    let k: i32 be i\n    let m: String be n\n");
}

#[test]
fn test_a_pattern_inside_a_pattern_gets_the_inner_type() {
    type_ok("let o be some((1, \"a\"))\nmatch o:\n    case some((n, s)):\n        let k: i32 be n\n        let m: String be s\n    case none:\n        show 0\n");
}

#[test]
fn test_fail_binds_a_string() {
    type_ok("let r: Result[i32] be ok(1)\nmatch r:\n    case ok(a):\n        show a\n    case fail(m):\n        let s: String be m\n");
}

// ----------------------------------------------------------
// Coverage
// ----------------------------------------------------------

#[test]
fn test_a_tuple_of_options_is_covered_by_all_its_parts() {
    type_ok("let t be (some(1), 2)\nmatch t:\n    case (some(a), c):\n        show a\n    case (none, c):\n        show c\n");
}

#[test]
fn test_a_tuple_match_with_a_missing_case() {
    let errors =
        type_errors("let t be (some(1), 2)\nmatch t:\n    case (some(a), c):\n        show a\n");

    assert!(matches!(
        errors.as_slice(),
        [SemanticErrorKind::NonExhaustiveMatch { .. }]
    ));
}

#[test]
fn test_a_tuple_of_two_options_needs_every_combination() {
    let source = "let t be (some(1), some(2))\nmatch t:\n    case (some(a), some(b)):\n        show a\n    case (none, _):\n        show 0\n";

    assert!(matches!(
        type_errors(source).as_slice(),
        [SemanticErrorKind::NonExhaustiveMatch { .. }]
    ));

    type_ok(&format!("{source}    case (_, none):\n        show 1\n"));
}

#[test]
fn test_a_struct_pattern_with_a_name_covers_everything() {
    type_ok(&with_point(
        "let p be Point(x: 1.0, y: 2.0)\nmatch p:\n    case Point(x: a):\n        show a\n",
    ));
}

#[test]
fn test_a_case_after_one_that_covers_everything() {
    let errors = type_errors(&with_point(
        "let p be Point(x: 1.0, y: 2.0)\nmatch p:\n    case Point(x: a):\n        show a\n    case _:\n        show 0\n",
    ));

    assert!(matches!(
        errors.as_slice(),
        [SemanticErrorKind::UnreachableCase]
    ));
}

#[test]
fn test_a_nested_case_that_is_already_covered() {
    let errors = type_errors("let o be some(1)\nmatch o:\n    case some(a):\n        show a\n    case some(_):\n        show 2\n    case none:\n        show 3\n");

    assert!(matches!(
        errors.as_slice(),
        [SemanticErrorKind::UnreachableCase]
    ));
}

#[test]
fn test_the_missing_cases_of_an_option_are_still_named() {
    let errors = type_errors("let o be some((1, 2))\nmatch o:\n    case none:\n        show 0\n");

    assert!(matches!(
        errors.as_slice(),
        [SemanticErrorKind::NonExhaustiveMatch { missing }] if missing == &vec!["some(value)"]
    ));
}

#[test]
fn test_the_message_for_a_tuple_asks_for_a_wildcard() {
    let errors = check(
        &parse("let t be (some(1), 2)\nmatch t:\n    case (some(a), c):\n        show a\n")
            .unwrap(),
    )
    .unwrap_err();

    assert_eq!(
        errors[0].kind.to_string(),
        "this match does not cover every possibility; add `case _:`"
    );
}

// ----------------------------------------------------------
// Running
// ----------------------------------------------------------

#[test]
fn test_run_a_tuple_destructuring() {
    assert_eq!(run("let (n, s) be (1, \"a\")\nshow n\nshow s\n"), "1\na\n");
}

#[test]
fn test_run_a_nested_destructuring() {
    assert_eq!(
        run("let (i, (j, k)) be (1, (2, \"z\"))\nshow j\nshow k\n"),
        "2\nz\n"
    );
}

#[test]
fn test_run_a_struct_destructuring() {
    assert_eq!(
        run(&with_point(
            "let Point(x: a, y: b) be Point(x: 1.5, y: 2.5)\nshow a + b\n"
        )),
        "4.0\n"
    );
}

#[test]
fn test_run_a_var_destructuring_can_change() {
    assert_eq!(
        run("var (a, b) be (1, 2)\nset a to a + 10\nshow a\nshow b\n"),
        "11\n2\n"
    );
}

#[test]
fn test_run_a_wildcard_ignores_a_part() {
    assert_eq!(run("let (_, b) be (1, 2)\nshow b\n"), "2\n");
}

#[test]
fn test_run_a_match_on_a_tuple() {
    assert_eq!(
        run("let t be (some(1), 5)\nmatch t:\n    case (some(a), c):\n        show a + c\n    case (none, c):\n        show c\n"),
        "6\n"
    );
    assert_eq!(
        run("let t: (Option[i32], i32) be (none(), 5)\nmatch t:\n    case (some(a), c):\n        show a + c\n    case (none, c):\n        show c\n"),
        "5\n"
    );
}

#[test]
fn test_run_a_match_on_a_struct() {
    assert_eq!(
        run(&with_point(
            "let p be Point(x: 1.0, y: 2.0)\nmatch p:\n    case Point(y: b):\n        show b\n"
        )),
        "2.0\n"
    );
}

#[test]
fn test_run_patterns_inside_an_option() {
    let source = "define function first(xs: List[i32]) returns Option[(i32, i32)]:\n    when length(xs) is at least 2:\n        return some((xs[0], xs[1]))\n    return none()\n\nmatch first([4, 5, 6]):\n    case some((a, b)):\n        show a + b\n    case none:\n        show \"none\"\n";

    assert_eq!(run(source), "9\n");
}

#[test]
fn test_run_the_first_matching_case_wins() {
    assert_eq!(
        run("let t: (Option[i32], Option[i32]) be (none(), none())\nmatch t:\n    case (some(a), _):\n        show 1\n    case (_, none):\n        show 2\n    case _:\n        show 3\n"),
        "2\n"
    );
}

#[test]
fn test_run_a_loop_over_enumerate() {
    assert_eq!(
        run("let names be [\"a\", \"b\"]\nrepeat for each (i, n) in enumerate(names):\n    show i\n    show n\n"),
        "0\na\n1\nb\n"
    );
}

#[test]
fn test_run_a_loop_over_structs() {
    assert_eq!(
        run(&with_point(
            "let ps be [Point(x: 1.0, y: 2.0), Point(x: 3.0, y: 4.0)]\nrepeat for each Point(x: a, y: b) in ps:\n    show a * b\n"
        )),
        "2.0\n12.0\n"
    );
}

#[test]
fn test_run_a_loop_over_zipped_pairs() {
    assert_eq!(
        run("repeat for each (a, b) in zip([1, 2], [3, 4]):\n    show a + b\n"),
        "4\n6\n"
    );
}

#[test]
fn test_run_a_pattern_in_a_lambda_body() {
    assert_eq!(
        run("let f be function(t: (i32, i32)) returns i32:\n    let (a, b) be t\n    return a * b\nshow f((3, 4))\n"),
        "12\n"
    );
}

#[test]
fn test_a_lambda_captures_a_destructured_name() {
    assert_eq!(
        run("let (k, _) be (10, 0)\nlet add be function(x: i32) returns i32:\n    return x + k\nshow add(1)\n"),
        "11\n"
    );
}

#[test]
fn test_a_destructured_name_can_shadow() {
    assert_eq!(
        run("let a be 1\nwhen true:\n    let (a, b) be (5, 6)\n    show a\nshow a\n"),
        "5\n1\n"
    );
}

#[test]
fn test_run_still_reports_a_runtime_error_in_the_value() {
    let message = runtime_error("var z be 0\nlet (a, b) be (10 / z, 1)\n");

    assert!(message.contains("zero"), "message: {message}");
}