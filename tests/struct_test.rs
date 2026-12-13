// Structs, tuples, field access, `set` through fields, and `zip`, `enumerate`, `take`, `drop`.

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

const POINT: &str = "define struct Point:\n    x: f32\n    y: f32\n\n";

fn with_point(rest: &str) -> String {
    format!("{POINT}{rest}")
}

// ----------------------------------------------------------
// Syntax
// ----------------------------------------------------------

#[test]
fn test_parse_a_struct_definition() {
    assert_eq!(tree(POINT), "(struct Point x:f32 y:f32)");
}

#[test]
fn test_parse_a_struct_literal() {
    assert_eq!(
        tree("let p be Point(x: 1.0, y: 2.0)\n"),
        "(let p (new Point x:1.0 y:2.0))"
    );
}

#[test]
fn test_parse_a_tuple_and_its_type() {
    assert_eq!(
        tree("let t: (i32, String) be (1, \"a\")\n"),
        "(let t: (i32, String) (tuple 1 \"a\"))"
    );
}

#[test]
fn test_a_grouping_is_not_a_tuple() {
    assert_eq!(
        tree("let x be (1 + 2) * 3\n"),
        "(let x (* (group (+ 1 2)) 3))"
    );
}

#[test]
fn test_parse_field_access() {
    assert_eq!(tree("show p.x\n"), "(show (. p x))");
    assert_eq!(tree("show t.0.1\n"), "(show (. (. t 0) 1))");
    assert_eq!(tree("show f(1).name\n"), "(show (. (call f 1) name))");
    assert_eq!(tree("show xs[0].x\n"), "(show (. (index xs 0) x))");
}

#[test]
fn test_parse_set_through_fields() {
    assert_eq!(tree("set p.x to 1.0\n"), "(set p.x 1.0)");
    assert_eq!(tree("set xs[1].items[0] to 5\n"), "(set xs[1].items[0] 5)");
    assert_eq!(tree("set t.0.1 to 5\n"), "(set t.0.1 5)");
}

#[test]
fn test_ranges_and_decimals_still_lex() {
    assert_eq!(tree("let r be 0..5\n"), "(let r (range 0 5))");
    assert_eq!(tree("let f be 1.5\n"), "(let f 1.5)");
    assert_eq!(tree("show t.0 + 1.5\n"), "(show (+ (. t 0) 1.5))");
}

#[test]
fn test_a_struct_needs_a_block_of_fields() {
    assert!(matches!(
        err_kind("define struct Empty:\nshow 1\n"),
        ParseErrorKind::MissingBlock { .. }
    ));
}

#[test]
fn test_a_struct_literal_cannot_mix_named_and_positional_arguments() {
    assert_eq!(
        err_kind("let p be Point(x: 1.0, 2.0)\n"),
        ParseErrorKind::MixedFieldArguments
    );
}

#[test]
fn test_a_one_element_tuple_type_is_an_error() {
    assert_eq!(
        err_kind("let t: (i32) be 1\n"),
        ParseErrorKind::TupleNeedsTwoElements
    );
}

#[test]
fn test_a_field_name_must_follow_the_dot() {
    assert!(matches!(
        err_kind("show p.\n"),
        ParseErrorKind::InvalidFieldName { .. }
    ));
}

#[test]
fn test_struct_is_a_reserved_word() {
    assert!(parse("let struct be 1\n").is_err());
}

// ----------------------------------------------------------
// Names
// ----------------------------------------------------------

#[test]
fn test_a_struct_can_be_used_before_its_definition() {
    let source =
        "let p be Point(x: 1.0, y: 2.0)\nshow p\n\ndefine struct Point:\n    x: f32\n    y: f32\n";

    assert_eq!(run(source), "Point(x: 1.0, y: 2.0)\n");
}

#[test]
fn test_a_struct_cannot_be_defined_twice() {
    let errors = name_errors("define struct A:\n    x: i32\n\ndefine struct A:\n    y: i32\n");

    assert!(matches!(
        errors.as_slice(),
        [SemanticErrorKind::AlreadyDeclared { .. }]
    ));
}

#[test]
fn test_a_struct_name_clashes_with_a_function() {
    let errors = name_errors(
        "define struct A:\n    x: i32\n\ndefine function A() returns i32:\n    return 1\n",
    );

    assert!(matches!(
        errors.as_slice(),
        [SemanticErrorKind::AlreadyDeclared { .. }]
    ));
}

#[test]
fn test_a_struct_can_only_be_defined_at_the_top_level() {
    let source = "define function f():\n    define struct A:\n        x: i32\n";

    assert_eq!(
        name_errors(source),
        vec![SemanticErrorKind::StructNotAtTopLevel]
    );

    let source = "when true:\n    define struct A:\n        x: i32\n";

    assert_eq!(
        name_errors(source),
        vec![SemanticErrorKind::StructNotAtTopLevel]
    );
}

#[test]
fn test_a_struct_is_built_with_names() {
    assert_eq!(
        name_errors(&with_point("let p be Point(1.0, 2.0)\n")),
        vec![SemanticErrorKind::StructNeedsFieldNames {
            name: "Point".to_string()
        }]
    );
}

#[test]
fn test_field_names_on_something_that_is_not_a_struct() {
    assert_eq!(
        name_errors("let n be 1\nlet p be n(x: 1)\n"),
        vec![SemanticErrorKind::NotAStruct {
            name: "n".to_string()
        }]
    );
    assert_eq!(
        name_errors("let p be nothing_here(x: 1)\n"),
        vec![SemanticErrorKind::UndefinedName {
            name: "nothing_here".to_string()
        }]
    );
}

#[test]
fn test_a_struct_name_is_not_a_value() {
    assert_eq!(
        name_errors(&with_point("let p be Point\n")),
        vec![SemanticErrorKind::StructUsedAsValue {
            name: "Point".to_string()
        }]
    );
}

#[test]
fn test_a_struct_cannot_be_assigned_to() {
    assert!(!name_errors(&with_point("set Point to 1\n")).is_empty());
}

#[test]
fn test_set_through_fields_needs_a_var() {
    assert_eq!(
        name_errors(&with_point(
            "let p be Point(x: 1.0, y: 2.0)\nset p.x to 3.0\n"
        )),
        vec![SemanticErrorKind::AssignToImmutable {
            name: "p".to_string()
        }]
    );
}

#[test]
fn test_a_function_can_use_a_struct_but_not_the_variables_around_it() {
    let source = with_point(
        "define function origin() returns Point:\n    return Point(x: 0.0, y: 0.0)\n\nshow origin()\n",
    );

    assert_eq!(run(&source), "Point(x: 0.0, y: 0.0)\n");
}

// ----------------------------------------------------------
// Types
// ----------------------------------------------------------

#[test]
fn test_field_types() {
    assert!(compile(&with_point(
        "let p be Point(x: 1.0, y: 2.0)\nlet a: f32 be p.x\n"
    ))
    .is_ok());
    assert!(!type_errors(&with_point(
        "let p be Point(x: 1.0, y: 2.0)\nlet a: i32 be p.x\n"
    ))
    .is_empty());
}

#[test]
fn test_a_field_value_must_have_the_field_type() {
    assert_eq!(
        type_errors(&with_point("let p be Point(x: 1, y: 2.0)\n")),
        vec![SemanticErrorKind::TypeMismatch {
            expected: Type::F32,
            found: Type::I32
        }]
    );
}

#[test]
fn test_missing_unknown_and_repeated_fields() {
    assert_eq!(
        type_errors(&with_point("let p be Point(x: 1.0)\n")),
        vec![SemanticErrorKind::MissingFields {
            struct_name: "Point".to_string(),
            fields: vec!["y".to_string()]
        }]
    );
    assert_eq!(
        type_errors(&with_point("let p be Point(x: 1.0, y: 2.0, z: 3.0)\n")),
        vec![SemanticErrorKind::UnknownField {
            type_name: "Point".to_string(),
            field: "z".to_string()
        }]
    );
    assert_eq!(
        type_errors(&with_point("let p be Point(x: 1.0, x: 2.0, y: 2.0)\n")),
        vec![SemanticErrorKind::DuplicateFieldValue {
            field: "x".to_string()
        }]
    );
}

#[test]
fn test_an_unknown_field_on_a_value() {
    assert_eq!(
        type_errors(&with_point("let p be Point(x: 1.0, y: 2.0)\nshow p.z\n")),
        vec![SemanticErrorKind::UnknownField {
            type_name: "Point".to_string(),
            field: "z".to_string()
        }]
    );
}

#[test]
fn test_a_value_without_fields() {
    assert_eq!(
        type_errors("let n be 1\nshow n.x\n"),
        vec![SemanticErrorKind::NoFields { found: Type::I32 }]
    );
}

#[test]
fn test_tuple_positions() {
    assert_eq!(
        type_errors("let t be (1, \"a\")\nshow t.2\n"),
        vec![SemanticErrorKind::TupleIndexOutOfRange {
            field: "2".to_string(),
            length: 2
        }]
    );
    assert_eq!(
        type_errors("let t be (1, \"a\")\nshow t.first\n"),
        vec![SemanticErrorKind::TupleIndexOutOfRange {
            field: "first".to_string(),
            length: 2
        }]
    );
}

#[test]
fn test_tuple_types_must_match_exactly() {
    assert!(compile("let t: (i32, String) be (1, \"a\")\n").is_ok());
    assert_eq!(
        type_errors("let t: (i32, String) be (1, 2)\n"),
        vec![SemanticErrorKind::TypeMismatch {
            expected: Type::String,
            found: Type::I32
        }]
    );
    assert!(!type_errors("let t: (i32, String) be (1, \"a\", 3)\n").is_empty());
}

#[test]
fn test_a_tuple_can_hold_values_that_need_a_known_type() {
    assert!(compile("let t: (i32, List[i32]) be (1, [])\n").is_ok());
    assert!(compile("let t: (i32, Option[i32]) be (1, none())\n").is_ok());
}

#[test]
fn test_a_struct_can_hold_values_that_need_a_known_type() {
    let source = "define struct Box:\n    items: List[i32]\n    maybe: Option[i32]\n\nlet b be Box(items: [], maybe: none())\nshow b\n";

    assert_eq!(run(source), "Box(items: [], maybe: none)\n");
}

#[test]
fn test_a_struct_type_is_not_another_struct_type() {
    let source =
        "define struct A:\n    x: i32\n\ndefine struct B:\n    x: i32\n\nlet a: A be B(x: 1)\n";

    assert_eq!(type_errors(source).len(), 1, "{:?}", type_errors(source));
}

#[test]
fn test_an_unknown_type_in_a_struct() {
    let errors = type_errors("define struct A:\n    x: Missing\n");

    assert!(matches!(
        errors.as_slice(),
        [SemanticErrorKind::UnknownType { .. }]
    ));
}

#[test]
fn test_a_struct_may_hold_structs_declared_later() {
    let source = "define struct Line:\n    start: Point\n    finish: Point\n\ndefine struct Point:\n    x: i32\n    y: i32\n\nlet l be Line(start: Point(x: 0, y: 0), finish: Point(x: 1, y: 1))\nshow l\n";

    assert_eq!(
        run(source),
        "Line(start: Point(x: 0, y: 0), finish: Point(x: 1, y: 1))\n"
    );
}

#[test]
fn test_a_struct_cannot_contain_itself() {
    let errors = type_errors("define struct Node:\n    next: Node\n");

    assert!(
        matches!(
            errors.as_slice(),
            [SemanticErrorKind::RecursiveStruct { .. }]
        ),
        "{errors:?}"
    );

    let errors = type_errors("define struct A:\n    b: B\n\ndefine struct B:\n    a: A\n");

    assert!(
        errors
            .iter()
            .any(|kind| matches!(kind, SemanticErrorKind::RecursiveStruct { .. })),
        "{errors:?}"
    );
}

#[test]
fn test_a_struct_may_hold_a_list_of_itself_only_through_a_list() {
    // A list is not part of the struct's size; still, the type must exist while it is read.
    let errors = type_errors("define struct Node:\n    children: List[Node]\n");

    assert!(
        matches!(
            errors.as_slice(),
            [SemanticErrorKind::RecursiveStruct { .. }]
        ),
        "{errors:?}"
    );
}

#[test]
fn test_a_field_declared_twice() {
    assert_eq!(
        type_errors("define struct A:\n    x: i32\n    x: f32\n"),
        vec![SemanticErrorKind::DuplicateFieldDeclaration {
            struct_name: "A".to_string(),
            field: "x".to_string()
        }]
    );
}

#[test]
fn test_set_through_a_field_is_type_checked() {
    assert!(compile(&with_point(
        "var p be Point(x: 1.0, y: 2.0)\nset p.x to 3.0\n"
    ))
    .is_ok());
    assert!(!type_errors(&with_point(
        "var p be Point(x: 1.0, y: 2.0)\nset p.x to 3\n"
    ))
    .is_empty());
    assert!(!type_errors(&with_point(
        "var p be Point(x: 1.0, y: 2.0)\nset p.z to 3.0\n"
    ))
    .is_empty());
}

#[test]
fn test_struct_and_tuple_types_in_signatures() {
    let source = with_point(
        "define function shift(p: Point, dx: f32) returns Point:\n    return Point(x: p.x + dx, y: p.y)\n\ndefine function swap(t: (i32, String)) returns (String, i32):\n    return (t.1, t.0)\n\nshow shift(Point(x: 1.0, y: 2.0), 0.5)\nshow swap((1, \"a\"))\n",
    );

    assert_eq!(run(&source), "Point(x: 1.5, y: 2.0)\n(\"a\", 1)\n");
}

// ----------------------------------------------------------
// Running
// ----------------------------------------------------------

#[test]
fn test_show_a_struct_and_a_tuple() {
    let source =
        with_point("show Point(y: 2.0, x: 1.0)\nshow (1, \"a\", 'c', true)\nshow ((1, 2), [3])\n");

    assert_eq!(
        run(&source),
        "Point(x: 1.0, y: 2.0)\n(1, \"a\", 'c', true)\n((1, 2), [3])\n"
    );
}

#[test]
fn test_text_and_interpolation() {
    let source = with_point(
        "let p be Point(x: 1.0, y: 2.0)\nlet t be (1, 2)\nshow text(p)\nshow f\"{p.x}, {t.1}, {t}\"\n",
    );

    assert_eq!(run(&source), "Point(x: 1.0, y: 2.0)\n1.0, 2, (1, 2)\n");
}

#[test]
fn test_fields_are_stored_in_declaration_order() {
    let source = with_point(
        "let a be Point(x: 1.0, y: 2.0)\nlet b be Point(y: 2.0, x: 1.0)\nshow a is equal to b\n",
    );

    assert_eq!(run(&source), "true\n");
}

#[test]
fn test_field_values_are_computed_in_written_order() {
    let source = "define struct Pair:\n    a: i32\n    b: i32\n\ndefine function say(n: i32) returns i32:\n    show n\n    return n\n\nlet p be Pair(b: say(1), a: say(2))\nshow p\n";

    assert_eq!(run(source), "1\n2\nPair(a: 2, b: 1)\n");
}

#[test]
fn test_nested_set() {
    let source = "define struct Point:\n    x: f32\n    y: f32\n\ndefine struct Line:\n    start: Point\n    finish: Point\n\nvar l be Line(start: Point(x: 0.0, y: 0.0), finish: Point(x: 1.0, y: 1.0))\nset l.finish.x to 9.5\nshow l\n";

    assert_eq!(
        run(source),
        "Line(start: Point(x: 0.0, y: 0.0), finish: Point(x: 9.5, y: 1.0))\n"
    );
}

#[test]
fn test_set_through_lists_and_tuples() {
    let source = with_point(
        "var points: List[Point] be [Point(x: 1.0, y: 1.0), Point(x: 2.0, y: 2.0)]\nset points[1].y to 7.0\nshow points\n\nvar t be (1, [1, 2])\nset t.0 to 5\nset t.1[0] to 9\nshow t\n",
    );

    assert_eq!(
        run(&source),
        "[Point(x: 1.0, y: 1.0), Point(x: 2.0, y: 7.0)]\n(5, [9, 2])\n"
    );
}

#[test]
fn test_list_functions_on_a_list_field() {
    let source = "define struct Bag:\n    items: List[i32]\n\nvar b be Bag(items: [3, 1, 2])\nappend(b.items, 0)\nsort(b.items)\nshow b\nshow pop(b.items)\nshow b.items\n";

    assert_eq!(
        run(source),
        "Bag(items: [0, 1, 2, 3])\nsome(3)\n[0, 1, 2]\n"
    );
}

#[test]
fn test_list_functions_on_a_field_of_a_list_element() {
    let source = "define struct Bag:\n    items: List[i32]\n\nvar bags: List[Bag] be [Bag(items: []), Bag(items: [1])]\nappend(bags[0].items, 5)\nshow bags\n";

    assert_eq!(run(source), "[Bag(items: [5]), Bag(items: [1])]\n");
}

#[test]
fn test_assignment_copies_a_struct() {
    let source =
        with_point("var a be Point(x: 1.0, y: 1.0)\nvar b be a\nset b.x to 5.0\nshow a\nshow b\n");

    assert_eq!(
        run(&source),
        "Point(x: 1.0, y: 1.0)\nPoint(x: 5.0, y: 1.0)\n"
    );
}

#[test]
fn test_a_function_receives_a_copy() {
    let source = with_point(
        "define function moved(p: Point) returns Point:\n    var q be p\n    set q.x to 100.0\n    return q\n\nlet a be Point(x: 1.0, y: 1.0)\nlet b be moved(a)\nshow a.x\nshow b.x\n",
    );

    assert_eq!(run(&source), "1.0\n100.0\n");
}

#[test]
fn test_a_tuple_is_copied_too() {
    let source = "var a be (1, 2)\nvar b be a\nset b.0 to 9\nshow a\nshow b\n";

    assert_eq!(run(source), "(1, 2)\n(9, 2)\n");
}

#[test]
fn test_equality() {
    let source = with_point(
        "show Point(x: 1.0, y: 2.0) is equal to Point(x: 1.0, y: 2.0)\nshow Point(x: 1.0, y: 2.0) is not equal to Point(x: 1.0, y: 3.0)\nshow (1, \"a\") is equal to (1, \"a\")\nshow (1, \"a\") is equal to (2, \"a\")\n",
    );

    assert_eq!(run(&source), "true\ntrue\ntrue\nfalse\n");
}

#[test]
fn test_no_order_for_structs_and_tuples() {
    assert!(!type_errors("show (1, 2) is less than (2, 3)\n").is_empty());
    assert!(!type_errors(&with_point(
        "show Point(x: 1.0, y: 1.0) is less than Point(x: 2.0, y: 2.0)\n"
    ))
    .is_empty());
}

#[test]
fn test_structs_with_functions_cannot_be_compared() {
    let source = "define struct Op:\n    run: Function[i32 -> i32]\n\ndefine function inc(n: i32) returns i32:\n    return n + 1\n\nshow Op(run: inc) is equal to Op(run: inc)\n";

    assert!(!type_errors(source).is_empty());
}

#[test]
fn test_a_function_stored_in_a_field_can_be_called() {
    let source = "define struct Op:\n    run: Function[i32 -> i32]\n\ndefine function inc(n: i32) returns i32:\n    return n + 1\n\nlet op be Op(run: inc)\nshow op.run(41)\n";

    assert_eq!(run(source), "42\n");
}

#[test]
fn test_contains_and_index_of_with_tuples() {
    let source = "let pairs be [(1, \"a\"), (2, \"b\")]\nshow contains(pairs, (2, \"b\"))\nshow index_of(pairs, (2, \"b\"))\nshow unique([(1, 1), (1, 1), (2, 2)])\n";

    assert_eq!(run(source), "true\nsome(1)\n[(1, 1), (2, 2)]\n");
}

#[test]
fn test_sorting_tuples_is_not_allowed() {
    assert!(!type_errors("var xs: List[(i32, i32)] be [(2, 1), (1, 2)]\nsort(xs)\n").is_empty());
}

#[test]
fn test_sort_by_a_field() {
    let source = "define struct Person:\n    name: String\n    age: i32\n\nvar people: List[Person] be [Person(name: \"Ann\", age: 30), Person(name: \"Bo\", age: 20)]\nsort_by(people, function(p) -> p.age)\nshow map(people, function(p) -> p.name)\n";

    assert_eq!(run(source), "[\"Bo\", \"Ann\"]\n");
}

#[test]
fn test_lambdas_can_use_structs() {
    let source = with_point(
        "let make be function(n: f32) returns Point:\n    return Point(x: n, y: n * 2.0)\n\nshow make(1.5)\n\nlet shifted be function(p: Point) -> Point(x: p.x + 1.0, y: p.y)\nshow shifted(make(1.0))\n",
    );

    assert_eq!(
        run(&source),
        "Point(x: 1.5, y: 3.0)\nPoint(x: 2.0, y: 2.0)\n"
    );
}

#[test]
fn test_a_closure_copies_a_struct() {
    let source = with_point(
        "var p be Point(x: 1.0, y: 1.0)\nlet read be function() -> p.x\nset p.x to 9.0\nshow read()\n",
    );

    assert_eq!(run(&source), "1.0\n");
}

#[test]
fn test_a_lambda_cannot_change_a_captured_struct() {
    let source = with_point(
        "var p be Point(x: 1.0, y: 1.0)\nlet f be function(n: f32):\n    set p.x to n\n",
    );

    assert_eq!(
        name_errors(&source),
        vec![SemanticErrorKind::CannotChangeCapturedVariable {
            name: "p".to_string()
        }]
    );
}

#[test]
fn test_indexing_an_array_of_structs() {
    let source = with_point(
        "let ps be [Point(x: 1.0, y: 1.0), Point(x: 2.0, y: 2.0)]\nshow ps[1].x\nrepeat for each p in ps:\n    show p.y\n",
    );

    assert_eq!(run(&source), "2.0\n1.0\n2.0\n");
}

#[test]
fn test_a_struct_in_an_option_with_match() {
    let source = with_point(
        "let found: Option[Point] be some(Point(x: 1.0, y: 2.0))\nmatch found:\n    case some(p):\n        show p.y\n    case none:\n        show 0.0\n",
    );

    assert_eq!(run(&source), "2.0\n");
}

#[test]
fn test_functions_can_return_two_values() {
    let source = "define function min_max(xs: List[i32]) returns (i32, i32):\n    return (min_of(xs), max_of(xs))\n\ndefine function min_of(xs: List[i32]) returns i32:\n    return unwrap(min_by(xs, function(n) -> n))\n\ndefine function max_of(xs: List[i32]) returns i32:\n    return unwrap(max_by(xs, function(n) -> n))\n\nlet r be min_max([3, 1, 2])\nshow r.0\nshow r.1\n";

    assert_eq!(run(source), "1\n3\n");
}

#[test]
fn test_a_tuple_index_out_of_range_cannot_happen_at_run_time() {
    assert!(!type_errors("let t be (1, 2)\nshow t.2\n").is_empty());
}

// ----------------------------------------------------------
// zip, enumerate, take, drop
// ----------------------------------------------------------

#[test]
fn test_zip() {
    assert_eq!(
        run("show zip([1, 2, 3], [\"a\", \"b\", \"c\"])\n"),
        "[(1, \"a\"), (2, \"b\"), (3, \"c\")]\n"
    );
}

#[test]
fn test_zip_has_the_type_of_a_list_of_tuples() {
    assert!(compile("let z: List[(i32, String)] be zip([1], [\"a\"])\n").is_ok());
    assert!(!type_errors("let z: List[(i32, i32)] be zip([1], [\"a\"])\n").is_empty());
}

#[test]
fn test_zip_of_different_lengths_is_a_runtime_error() {
    let message = runtime_error("show zip([1, 2, 3], [1])\n");

    assert!(
        message.contains("`zip`") && message.contains("3 and 1"),
        "{message}"
    );
}

#[test]
fn test_zip_of_empty_lists() {
    let source = "let a: List[i32] be []\nlet b: List[i32] be []\nshow length(zip(a, b))\n";

    assert_eq!(run(source), "0\n");
}

#[test]
fn test_zip_needs_lists() {
    let errors = type_errors("show zip(1, [2])\n");

    assert!(matches!(
        errors.first(),
        Some(SemanticErrorKind::ExpectedKind { .. })
    ));
}

#[test]
fn test_enumerate() {
    assert_eq!(
        run("show enumerate([\"a\", \"b\"])\n"),
        "[(0, \"a\"), (1, \"b\")]\n"
    );
    assert!(compile("let e: List[(i32, String)] be enumerate([\"a\"])\n").is_ok());
}

#[test]
fn test_loop_over_enumerate() {
    let source =
        "repeat for each pair in enumerate([\"x\", \"y\"]):\n    show f\"{pair.0}={pair.1}\"\n";

    assert_eq!(run(source), "0=x\n1=y\n");
}

#[test]
fn test_zip_then_map() {
    let source = "let pairs be zip([1, 2], [10, 20])\nshow map(pairs, function(p) -> p.0 + p.1)\n";

    assert_eq!(run(source), "[11, 22]\n");
}

#[test]
fn test_take_and_drop() {
    let source = "let xs be [1, 2, 3, 4, 5]\nshow take(xs, 2)\nshow drop(xs, 2)\nshow take(xs, 0)\nshow drop(xs, 0)\nshow take(xs, 99)\nshow drop(xs, 99)\n";

    assert_eq!(
        run(source),
        "[1, 2]\n[3, 4, 5]\n[]\n[1, 2, 3, 4, 5]\n[1, 2, 3, 4, 5]\n[]\n"
    );
}

#[test]
fn test_take_and_drop_do_not_change_the_list() {
    let source = "var xs be [1, 2, 3]\nlet a be take(xs, 1)\nlet b be drop(xs, 1)\nshow xs\nshow a\nshow b\n";

    assert_eq!(run(source), "[1, 2, 3]\n[1]\n[2, 3]\n");
}

#[test]
fn test_a_negative_count_is_a_runtime_error() {
    for name in ["take", "drop"] {
        let message = runtime_error(&format!("show {name}([1, 2], 0 - 1)\n"));

        assert!(
            message.contains(name) && message.contains("-1"),
            "{message}"
        );
    }
}

#[test]
fn test_take_and_drop_need_an_integer() {
    for name in ["take", "drop"] {
        let errors = type_errors(&format!("show {name}([1, 2], \"x\")\n"));

        assert!(
            matches!(
                errors.as_slice(),
                [SemanticErrorKind::ArgumentTypeMismatch { position: 2, .. }]
            ),
            "{name}: {errors:?}"
        );
    }
}

#[test]
fn test_take_and_drop_on_an_array_give_a_list() {
    assert!(compile("let xs: List[i32] be take([1, 2, 3], 2)\n").is_ok());
}

#[test]
fn test_wrong_argument_counts() {
    for source in [
        "show zip([1])\n",
        "show enumerate([1], [2])\n",
        "show take([1])\n",
        "show drop([1])\n",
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
    let source = "define function take(n: i32) returns i32:\n    return n + 1\n\nshow take(1)\n";

    assert_eq!(run(source), "2\n");
}

#[test]
fn test_zip_with_still_works_beside_zip() {
    assert_eq!(
        run("show zip_with([1, 2], [3, 4], function(a, b) -> a * b)\n"),
        "[3, 8]\n"
    );
}