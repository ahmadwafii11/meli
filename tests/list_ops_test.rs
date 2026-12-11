// `remove_at`, `try_remove_at`, `insert_at`, `contains`, `index_of`, `slice`,
// and `append`/`pop` on a place such as `rows[0]`.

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

const NUMBERS: &str = "var xs: List[i32] be [10, 20, 30, 40]\n";

// ----------------------------------------------------------
// remove_at / try_remove_at
// ----------------------------------------------------------

#[test]
fn test_remove_at_returns_the_element_and_shrinks_the_list() {
    let source = format!("{NUMBERS}show remove_at(xs, 1)\nshow xs\nshow length(xs)\n");

    assert_eq!(run(&source), "20\n[10, 30, 40]\n3\n");
}

#[test]
fn test_remove_at_can_be_a_statement() {
    let source = format!("{NUMBERS}remove_at(xs, 0)\nremove_at(xs, 2)\nshow xs\n");

    assert_eq!(run(&source), "[20, 30]\n");
}

#[test]
fn test_remove_at_out_of_bounds_stops_the_program() {
    let message = runtime_error(&format!("{NUMBERS}remove_at(xs, 4)\n"));

    assert!(message.contains("index 4"), "{message}");
    assert!(message.contains("length 4"), "{message}");
    assert!(runtime_error(&format!("{NUMBERS}remove_at(xs, -1)\n")).contains("index -1"));
}

#[test]
fn test_try_remove_at_gives_an_option() {
    let source = format!(
        "{NUMBERS}show try_remove_at(xs, 9)\nshow try_remove_at(xs, -1)\nshow try_remove_at(xs, 3)\nshow xs\n"
    );

    assert_eq!(run(&source), "none\nnone\nsome(40)\n[10, 20, 30]\n");
}

#[test]
fn test_a_failed_remove_changes_nothing() {
    let source = format!("{NUMBERS}show try_remove_at(xs, 9)\nshow xs\n");

    assert_eq!(run(&source), "none\n[10, 20, 30, 40]\n");
}

#[test]
fn test_remove_at_types() {
    assert!(compile(&format!("{NUMBERS}let x: i32 be remove_at(xs, 0)\n")).is_ok());
    assert!(compile(&format!(
        "{NUMBERS}let x: Option[i32] be try_remove_at(xs, 0)\n"
    ))
    .is_ok());
    assert_eq!(
        type_errors(&format!("{NUMBERS}remove_at(xs, \"a\")\n")),
        vec![SemanticErrorKind::ArgumentTypeMismatch {
            function: "remove_at".to_string(),
            position: 2,
            expected: Type::I32,
            found: Type::String
        }]
    );
    assert_eq!(
        type_errors("var a: Array[i32, 2] be [1, 2]\nremove_at(a, 0)\n"),
        vec![SemanticErrorKind::ExpectedKind {
            needs: "a List",
            found: Type::Array(Box::new(Type::I32), 2)
        }]
    );
}

// ----------------------------------------------------------
// insert_at
// ----------------------------------------------------------

#[test]
fn test_insert_at_the_start_the_middle_and_the_end() {
    let source = format!(
        "{NUMBERS}insert_at(xs, 0, 5)\ninsert_at(xs, 3, 25)\ninsert_at(xs, length(xs), 99)\nshow xs\n"
    );

    assert_eq!(run(&source), "[5, 10, 20, 25, 30, 40, 99]\n");
}

#[test]
fn test_insert_at_into_an_empty_list() {
    assert_eq!(
        run("var xs: List[String] be []\ninsert_at(xs, 0, \"a\")\nshow xs\n"),
        "[\"a\"]\n"
    );
}

#[test]
fn test_insert_at_out_of_bounds() {
    assert!(runtime_error(&format!("{NUMBERS}insert_at(xs, 5, 1)\n")).contains("index 5"));
    assert!(runtime_error(&format!("{NUMBERS}insert_at(xs, -1, 1)\n")).contains("index -1"));
}

#[test]
fn test_insert_at_types() {
    assert_eq!(
        type_errors(&format!("{NUMBERS}insert_at(xs, 0, \"a\")\n")),
        vec![SemanticErrorKind::ArgumentTypeMismatch {
            function: "insert_at".to_string(),
            position: 3,
            expected: Type::I32,
            found: Type::String
        }]
    );
    assert!(compile(&format!("{NUMBERS}let r: i32 be insert_at(xs, 0, 1)\n")).is_err());
}

#[test]
fn test_insert_at_checks_the_value_against_the_element_type() {
    // `[]` and `none()` need the element type to be known; it is, here.
    assert!(compile("var xs: List[List[i32]] be []\ninsert_at(xs, 0, [])\n").is_ok());
    assert!(compile("var xs: List[Option[i32]] be []\ninsert_at(xs, 0, none())\n").is_ok());
}

// ----------------------------------------------------------
// Only a `var` list can change
// ----------------------------------------------------------

#[test]
fn test_these_need_a_var_list() {
    for function in [
        "remove_at(xs, 0)",
        "try_remove_at(xs, 0)",
        "insert_at(xs, 0, 1)",
    ] {
        let name = function.split('(').next().unwrap();

        assert_eq!(
            type_errors(&format!("let xs: List[i32] be [1]\n{function}\n")),
            vec![SemanticErrorKind::MutateImmutable {
                function: match name {
                    "remove_at" => "remove_at",
                    "try_remove_at" => "try_remove_at",
                    _ => "insert_at",
                },
                name: "xs".to_string()
            }],
            "{function}"
        );
    }
}

#[test]
fn test_a_function_result_is_not_a_place() {
    assert_eq!(
        type_errors("remove_at(split(\"a,b\", \",\"), 0)\n"),
        vec![SemanticErrorKind::MutationTargetNotVariable {
            function: "remove_at"
        }]
    );
    assert_eq!(
        type_errors("append([1], 1)\n"),
        vec![SemanticErrorKind::AppendTargetNotVariable]
    );
    assert_eq!(
        type_errors("var xs: List[i32] be [1]\npop(first(xs))\n"),
        vec![SemanticErrorKind::PopTargetNotVariable]
    );
}

#[test]
fn test_a_parameter_cannot_be_changed() {
    assert_eq!(
        type_errors("define function f(p: List[List[i32]]):\n    append(p[0], 1)\n"),
        vec![SemanticErrorKind::AppendToImmutable {
            name: "p".to_string()
        }]
    );
}

#[test]
fn test_names_inside_a_place_are_checked() {
    assert_eq!(
        type_errors("var rows: List[List[i32]] be [[1]]\nappend(rows[nothing], 1)\n"),
        vec![SemanticErrorKind::UndefinedName {
            name: "nothing".to_string()
        }]
    );
}

#[test]
fn test_a_user_function_with_the_same_name_is_unaffected() {
    let source = "\
define function remove_at(xs: List[i32], i: i32) returns i32:
    return i

let xs: List[i32] be [1]
show remove_at(xs, 7)
";

    assert_eq!(run(source), "7\n");
}

// ----------------------------------------------------------
// append, pop, remove_at and insert_at on `rows[i]`
// ----------------------------------------------------------

#[test]
fn test_append_to_an_inner_list() {
    let source = "\
var rows: List[List[i32]] be [[1], [2]]
append(rows[0], 7)
append(rows[1], 8)
show rows
";

    assert_eq!(run(source), "[[1, 7], [2, 8]]\n");
}

#[test]
fn test_pop_remove_and_insert_on_an_inner_list() {
    let source = "\
var rows: List[List[i32]] be [[1, 2, 3], [4, 5]]
show pop(rows[0])
show remove_at(rows[1], 0)
insert_at(rows[1], 1, 9)
show rows
show try_remove_at(rows[0], 5)
";

    assert_eq!(run(source), "some(3)\n4\n[[1, 2], [5, 9]]\nnone\n");
}

#[test]
fn test_deeper_places_and_computed_indices() {
    let source = "\
var cube: List[List[List[i32]]] be [[[1]], [[2]]]
let k be 1
append(cube[k][0], 3)
show cube
";

    assert_eq!(run(source), "[[[1]], [[2, 3]]]\n");
}

#[test]
fn test_an_outer_index_out_of_bounds() {
    let message = runtime_error("var rows: List[List[i32]] be [[1]]\nappend(rows[3], 1)\n");

    assert!(message.contains("index 3"), "{message}");
}

#[test]
fn test_the_inner_list_is_not_shared_with_copies() {
    let source = "\
var rows: List[List[i32]] be [[1]]
let copy be rows
append(rows[0], 2)
show rows
show copy
";

    assert_eq!(run(source), "[[1, 2]]\n[[1]]\n");
}

#[test]
fn test_the_inner_list_is_not_shared_with_a_copy_of_the_inner_list() {
    let source = "\
var rows: List[List[i32]] be [[1]]
let inner be rows[0]
append(rows[0], 2)
show inner
show rows
";

    assert_eq!(run(source), "[1]\n[[1, 2]]\n");
}

#[test]
fn test_the_wrong_element_type_for_an_inner_list() {
    assert_eq!(
        type_errors("var rows: List[List[i32]] be [[1]]\nappend(rows[0], \"a\")\n"),
        vec![SemanticErrorKind::ArgumentTypeMismatch {
            function: "append".to_string(),
            position: 2,
            expected: Type::I32,
            found: Type::String
        }]
    );
}

// ----------------------------------------------------------
// contains / index_of
// ----------------------------------------------------------

#[test]
fn test_contains_in_lists_and_arrays() {
    let source = "\
let xs: List[i32] be [1, 2, 3]
let a: Array[String, 2] be [\"x\", \"y\"]
show contains(xs, 2)
show contains(xs, 5)
show contains(a, \"y\")
show contains(a, \"z\")
let empty: List[i32] be []
show contains(empty, 1)
";

    assert_eq!(run(source), "true\nfalse\ntrue\nfalse\nfalse\n");
}

#[test]
fn test_contains_works_for_other_comparable_elements() {
    let source = "\
let lists: List[List[i32]] be [[1], [2, 3]]
show contains(lists, [2, 3])
show contains(lists, [3])
let options: List[Option[i32]] be [some(1), none()]
show contains(options, none())
let chars: List[char] be ['a', 'b']
show contains(chars, 'b')
let flags: List[bool] be [true]
show contains(flags, false)
";

    assert_eq!(run(source), "true\nfalse\ntrue\ntrue\nfalse\n");
}

#[test]
fn test_contains_in_a_string() {
    let source = "\
show contains(\"hello\", \"ell\")
show contains(\"hello\", \"\")
show contains(\"hello\", \"xyz\")
show contains(\"\", \"a\")
";

    assert_eq!(run(source), "true\ntrue\nfalse\nfalse\n");
}

#[test]
fn test_index_of() {
    let source = "\
let xs: List[String] be [\"a\", \"b\", \"a\"]
show index_of(xs, \"a\")
show index_of(xs, \"b\")
show index_of(xs, \"c\")
show unwrap_or(index_of(xs, \"c\"), -1)
";

    assert_eq!(run(source), "some(0)\nsome(1)\nnone\n-1\n");
}

#[test]
fn test_index_of_with_match() {
    let source = "\
let xs: List[i32] be [5, 6]
match index_of(xs, 6):
    case some(position):
        show f\"found at {position}\"
    case none:
        show \"missing\"
";

    assert_eq!(run(source), "found at 1\n");
}

#[test]
fn test_search_types() {
    assert_eq!(
        type_errors("let xs: List[i32] be [1]\nshow contains(xs, \"a\")\n"),
        vec![SemanticErrorKind::ArgumentTypeMismatch {
            function: "contains".to_string(),
            position: 2,
            expected: Type::I32,
            found: Type::String
        }]
    );
    assert_eq!(
        type_errors("show contains(\"abc\", 1)\n"),
        vec![SemanticErrorKind::ArgumentTypeMismatch {
            function: "contains".to_string(),
            position: 2,
            expected: Type::String,
            found: Type::I32
        }]
    );
    assert_eq!(
        type_errors("show contains(5, 1)\n"),
        vec![SemanticErrorKind::ExpectedKind {
            needs: "a List or an Array",
            found: Type::I32
        }]
    );
    assert_eq!(
        type_errors("show index_of(\"abc\", \"a\")\n"),
        vec![SemanticErrorKind::ExpectedKind {
            needs: "a List or an Array",
            found: Type::String
        }]
    );
    assert!(compile("let xs: List[i32] be [1]\nlet b: bool be contains(xs, 1)\n").is_ok());
    assert!(compile("let xs: List[i32] be [1]\nlet b: Option[i32] be index_of(xs, 1)\n").is_ok());
}

// ----------------------------------------------------------
// slice
// ----------------------------------------------------------

#[test]
fn test_slice_of_a_list_is_a_new_list() {
    let source = "\
var xs: List[i32] be [1, 2, 3, 4, 5]
let middle be slice(xs, 1, 4)
append(xs, 6)
show middle
show xs
show slice(xs, 0, 0)
show slice(xs, 0, length(xs))
show slice(xs, 6, 6)
";

    assert_eq!(
        run(source),
        "[2, 3, 4]\n[1, 2, 3, 4, 5, 6]\n[]\n[1, 2, 3, 4, 5, 6]\n[]\n"
    );
}

#[test]
fn test_slice_of_an_array_is_a_list() {
    let source = "\
let a: Array[i32, 4] be [1, 2, 3, 4]
let part: List[i32] be slice(a, 2, 4)
show part
";

    assert_eq!(run(source), "[3, 4]\n");
}

#[test]
fn test_slice_of_a_string_counts_characters() {
    let source = "\
show slice(\"héllo wörld\", 1, 5)
show slice(\"abc\", 3, 3)
show length(slice(\"abc\", 0, 3))
";

    assert_eq!(run(source), "éllo\n\n3\n");
}

#[test]
fn test_slice_with_bad_bounds_stops_the_program() {
    for bounds in ["2, 1", "-1, 2", "0, 4", "4, 5"] {
        let message = runtime_error(&format!(
            "let xs: List[i32] be [1, 2, 3]\nshow slice(xs, {bounds})\n"
        ));

        assert!(message.contains("cannot slice"), "{bounds}: {message}");
        assert!(message.contains("length 3"), "{bounds}: {message}");
    }

    assert!(runtime_error("show slice(\"abc\", 0, 9)\n").contains("cannot slice"));
}

#[test]
fn test_slice_types() {
    assert_eq!(
        type_errors("let xs: List[i32] be [1]\nlet s: List[f32] be slice(xs, 0, 1)\n"),
        vec![SemanticErrorKind::TypeMismatch {
            expected: list_of(Type::F32),
            found: list_of(Type::I32)
        }]
    );
    assert_eq!(
        type_errors("show slice(\"abc\", 0.5, 1)\n"),
        vec![SemanticErrorKind::ArgumentTypeMismatch {
            function: "slice".to_string(),
            position: 2,
            expected: Type::I32,
            found: Type::F32
        }]
    );
    assert!(compile("let s: String be slice(\"abc\", 0, 1)\n").is_ok());
    assert_eq!(
        type_errors("show slice(5, 0, 1)\n"),
        vec![SemanticErrorKind::ExpectedKind {
            needs: "a List or an Array",
            found: Type::I32
        }]
    );
}

#[test]
fn test_wrong_argument_counts_are_name_errors() {
    for source in [
        "show slice(\"a\", 0)\n",
        "show contains(\"a\")\n",
        "var xs: List[i32] be [1]\ninsert_at(xs, 0)\n",
        "var xs: List[i32] be [1]\nremove_at(xs)\n",
    ] {
        assert!(compile(source).is_err(), "{source}");
    }
}

#[test]
fn test_a_loop_that_removes_and_inserts() {
    let source = "\
var xs: List[i32] be [1, 2, 3, 4, 5, 6]
var i be 0
repeat while i is less than length(xs):
    when xs[i] % 2 is equal to 0:
        remove_at(xs, i)
    otherwise:
        set i to i + 1
show xs
insert_at(xs, 1, 100)
show xs
show slice(xs, 1, 2)
";

    assert_eq!(run(source), "[1, 3, 5]\n[1, 100, 3, 5]\n[100]\n");
}