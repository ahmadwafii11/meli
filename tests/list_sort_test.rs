// `sort`, `reverse`, `sorted`, `reversed`, `extend`, and arrays that hold lists.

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

// ----------------------------------------------------------
// sort / reverse
// ----------------------------------------------------------

#[test]
fn test_sort_numbers_strings_and_chars() {
    let source = "\
var numbers: List[i32] be [3, -1, 2, 2, 0]
var words: List[String] be [\"pear\", \"Apple\", \"fig\", \"\"]
var letters: List[char] be ['c', 'a', 'b']
sort(numbers)
sort(words)
sort(letters)
show numbers
show words
show letters
";

    assert_eq!(
        run(source),
        "[-1, 0, 2, 2, 3]\n[\"\", \"Apple\", \"fig\", \"pear\"]\n['a', 'b', 'c']\n"
    );
}

#[test]
fn test_sort_floats_puts_nan_last() {
    let source = "\
var xs: List[f32] be [2.5, 0.0 / 0.0, -1.0, 0.5]
sort(xs)
show xs
";

    assert_eq!(run(source), "[-1.0, 0.5, 2.5, NaN]\n");
}

#[test]
fn test_sort_empty_and_single() {
    assert_eq!(
        run("var xs: List[i32] be []\nsort(xs)\nreverse(xs)\nshow xs\nvar ys: List[i32] be [1]\nsort(ys)\nshow ys\n"),
        "[]\n[1]\n"
    );
}

#[test]
fn test_reverse_in_place() {
    assert_eq!(
        run("var xs: List[i32] be [1, 2, 3]\nreverse(xs)\nshow xs\n"),
        "[3, 2, 1]\n"
    );
}

#[test]
fn test_sort_then_reverse_is_descending() {
    assert_eq!(
        run("var xs: List[i32] be [2, 9, 4]\nsort(xs)\nreverse(xs)\nshow xs\n"),
        "[9, 4, 2]\n"
    );
}

#[test]
fn test_sort_is_a_statement() {
    assert!(compile("var xs: List[i32] be [1]\nlet r: i32 be sort(xs)\n").is_err());
}

#[test]
fn test_sort_does_not_touch_copies() {
    let source = "\
var xs: List[i32] be [2, 1]
let copy be xs
sort(xs)
show xs
show copy
";

    assert_eq!(run(source), "[1, 2]\n[2, 1]\n");
}

#[test]
fn test_sort_in_a_function_on_a_list_it_owns() {
    let source = "\
define function top(xs: List[i32]) returns i32:
    var copy be xs
    sort(copy)
    return copy[length(copy) - 1]

let numbers: List[i32] be [4, 9, 2]
show top(numbers)
show numbers
";

    assert_eq!(run(source), "9\n[4, 9, 2]\n");
}

// ----------------------------------------------------------
// sorted / reversed
// ----------------------------------------------------------

#[test]
fn test_sorted_and_reversed_return_new_lists() {
    let source = "\
let xs: List[i32] be [3, 1, 2]
let a be sorted(xs)
let b be reversed(xs)
show xs
show a
show b
";

    assert_eq!(run(source), "[3, 1, 2]\n[1, 2, 3]\n[2, 1, 3]\n");
}

#[test]
fn test_sorted_and_reversed_accept_arrays_and_give_lists() {
    let source = "\
let a: Array[i32, 3] be [3, 1, 2]
let s: List[i32] be sorted(a)
let r: List[i32] be reversed(a)
show s
show r
show length(sorted(\"x\" + \"y\" + \"\" ) )
";

    // The last line is not valid (a String is not a list), so the whole program is rejected.
    assert!(compile(source).is_err());
    assert_eq!(
        run(&source.replace("show length(sorted(\"x\" + \"y\" + \"\" ) )\n", "")),
        "[1, 2, 3]\n[2, 1, 3]\n"
    );
}

#[test]
fn test_reversed_works_for_any_element_type() {
    let source = "\
let xs: List[List[i32]] be [[1], [2, 3]]
show reversed(xs)
let flags: List[bool] be [true, false]
show reversed(flags)
";

    assert_eq!(run(source), "[[2, 3], [1]]\n[false, true]\n");
}

#[test]
fn test_sorted_result_type() {
    assert!(compile("let xs: List[i32] be [1]\nlet s: List[i32] be sorted(xs)\n").is_ok());
    assert_eq!(
        type_errors("let xs: List[i32] be [1]\nlet s: List[f32] be sorted(xs)\n"),
        vec![SemanticErrorKind::TypeMismatch {
            expected: list_of(Type::F32),
            found: list_of(Type::I32)
        }]
    );
}

// ----------------------------------------------------------
// Types of the elements
// ----------------------------------------------------------

#[test]
fn test_only_ordered_elements_can_be_sorted() {
    for (source, found) in [
        (
            "var xs: List[bool] be [true]\nsort(xs)\n",
            list_of(Type::Bool),
        ),
        (
            "var xs: List[List[i32]] be [[1]]\nsort(xs)\n",
            list_of(list_of(Type::I32)),
        ),
        (
            "let xs: List[Option[i32]] be [some(1)]\nshow sorted(xs)\n",
            list_of(Type::Option(Box::new(Type::I32))),
        ),
    ] {
        assert_eq!(
            type_errors(source),
            vec![SemanticErrorKind::NotSortableElements { found }],
            "{source}"
        );
    }
}

#[test]
fn test_reverse_does_not_need_ordered_elements() {
    assert!(compile("var xs: List[bool] be [true]\nreverse(xs)\n").is_ok());
}

#[test]
fn test_these_need_a_list() {
    assert_eq!(
        type_errors("var a: Array[i32, 2] be [1, 2]\nsort(a)\n"),
        vec![SemanticErrorKind::ExpectedKind {
            needs: "a List",
            found: Type::Array(Box::new(Type::I32), 2)
        }]
    );
    assert_eq!(
        type_errors("show sorted(5)\n"),
        vec![SemanticErrorKind::ExpectedKind {
            needs: "a List or an Array",
            found: Type::I32
        }]
    );
    assert_eq!(
        type_errors("var s be \"abc\"\nreverse(s)\n"),
        vec![SemanticErrorKind::ExpectedKind {
            needs: "a List",
            found: Type::String
        }]
    );
}

#[test]
fn test_these_need_a_var_list() {
    for (call, name) in [
        ("sort(xs)", "sort"),
        ("reverse(xs)", "reverse"),
        ("extend(xs, [1])", "extend"),
    ] {
        let function = match name {
            "sort" => "sort",
            "reverse" => "reverse",
            _ => "extend",
        };

        assert_eq!(
            type_errors(&format!("let xs: List[i32] be [1]\n{call}\n")),
            vec![SemanticErrorKind::MutateImmutable {
                function,
                name: "xs".to_string()
            }],
            "{call}"
        );
    }

    assert_eq!(
        type_errors("sort(split(\"b,a\", \",\"))\n"),
        vec![SemanticErrorKind::MutationTargetNotVariable { function: "sort" }]
    );
}

// ----------------------------------------------------------
// extend
// ----------------------------------------------------------

#[test]
fn test_extend_with_a_list_an_array_and_a_literal() {
    let source = "\
var xs: List[i32] be [1]
let more: List[i32] be [2, 3]
let a: Array[i32, 2] be [4, 5]
extend(xs, more)
extend(xs, a)
extend(xs, [6])
extend(xs, [])
show xs
show more
";

    assert_eq!(run(source), "[1, 2, 3, 4, 5, 6]\n[2, 3]\n");
}

#[test]
fn test_extend_with_itself_doubles_the_list() {
    assert_eq!(
        run("var xs: List[i32] be [1, 2]\nextend(xs, xs)\nshow xs\n"),
        "[1, 2, 1, 2]\n"
    );
}

#[test]
fn test_extend_does_not_change_the_other_list() {
    let source = "\
var xs: List[i32] be [1]
var ys: List[i32] be [2]
extend(xs, ys)
append(ys, 3)
show xs
show ys
";

    assert_eq!(run(source), "[1, 2]\n[2, 3]\n");
}

#[test]
fn test_extend_checks_the_element_type() {
    assert_eq!(
        type_errors("var xs: List[i32] be [1]\nextend(xs, [\"a\"])\n"),
        vec![SemanticErrorKind::TypeMismatch {
            expected: Type::I32,
            found: Type::String
        }]
    );
    assert_eq!(
        type_errors("var xs: List[i32] be [1]\nlet ys: List[f32] be [1.0]\nextend(xs, ys)\n"),
        vec![SemanticErrorKind::ArgumentTypeMismatch {
            function: "extend".to_string(),
            position: 2,
            expected: list_of(Type::I32),
            found: list_of(Type::F32)
        }]
    );
    assert_eq!(
        type_errors("var xs: List[i32] be [1]\nextend(xs, 5)\n"),
        vec![SemanticErrorKind::ArgumentTypeMismatch {
            function: "extend".to_string(),
            position: 2,
            expected: list_of(Type::I32),
            found: Type::I32
        }]
    );
}

#[test]
fn test_extend_stops_at_the_list_limit() {
    // 2^23 elements fit; doubling them again passes 10,000,000.
    let source = "\
var xs: List[i32] be [1]
repeat for each i in 0..24:
    extend(xs, xs)
";

    assert!(runtime_error(source).contains("10000000"));
}

// ----------------------------------------------------------
// Places
// ----------------------------------------------------------

#[test]
fn test_sort_reverse_and_extend_on_inner_lists() {
    let source = "\
var rows: List[List[i32]] be [[3, 1, 2], [9, 8]]
sort(rows[0])
reverse(rows[1])
extend(rows[1], rows[0])
show rows
";

    assert_eq!(run(source), "[[1, 2, 3], [8, 9, 1, 2, 3]]\n");
}

#[test]
fn test_an_array_of_lists() {
    let source = "\
var buckets: Array[List[i32], 2] be [[2, 1], []]
append(buckets[1], 5)
sort(buckets[0])
extend(buckets[1], buckets[0])
insert_at(buckets[0], 0, 9)
show buckets
show length(buckets)
show length(buckets[1])
";

    assert_eq!(run(source), "[[9, 1, 2], [5, 1, 2]]\n2\n3\n");
}

#[test]
fn test_an_array_of_lists_keeps_its_length() {
    assert!(compile("var a: Array[List[i32], 2] be [[1]]\n").is_err());
    assert!(compile("var a: Array[List[i32], 1] be [[1], [2]]\n").is_err());
}

#[test]
fn test_an_array_of_lists_checks_each_element() {
    assert_eq!(
        type_errors("var a: Array[List[i32], 2] be [[1], [\"x\"]]\n"),
        vec![SemanticErrorKind::TypeMismatch {
            expected: Type::I32,
            found: Type::String
        }]
    );
}

#[test]
fn test_an_array_of_lists_is_a_value() {
    let source = "\
var a: Array[List[i32], 1] be [[1]]
let copy be a
append(a[0], 2)
show a
show copy
";

    assert_eq!(run(source), "[[1, 2]]\n[[1]]\n");
}

#[test]
fn test_a_let_array_of_lists_cannot_change() {
    assert_eq!(
        type_errors("let a: Array[List[i32], 1] be [[1]]\nappend(a[0], 2)\n"),
        vec![SemanticErrorKind::AppendToImmutable {
            name: "a".to_string()
        }]
    );
}

#[test]
fn test_an_array_of_options_and_results() {
    let source = "\
let a: Array[Option[i32], 2] be [some(1), none()]
show a
let r: Array[Result[i32], 2] be [ok(1), fail(\"x\")]
show r
";

    assert_eq!(run(source), "[some(1), none]\n[ok(1), fail(\"x\")]\n");
}

#[test]
fn test_an_array_of_arrays_still_works() {
    assert_eq!(
        run("let a: Array[Array[i32, 2], 2] be [[1, 2], [3, 4]]\nshow a\n"),
        "[[1, 2], [3, 4]]\n"
    );
}

#[test]
fn test_a_function_can_take_and_return_an_array_of_lists() {
    let source = "\
define function make() returns Array[List[i32], 2]:
    return [[1], [2, 3]]

var a: Array[List[i32], 2] be make()
append(a[0], 4)
show a
";

    assert_eq!(run(source), "[[1, 4], [2, 3]]\n");
}