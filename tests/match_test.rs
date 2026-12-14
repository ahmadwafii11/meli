// `match` and `case` on Option and Result.

mod common;

use common::{err_kind, tree};
use melilang::driver::{compile, run_source, RunError};
use melilang::lexer::{tokenize, TokenKind};
use melilang::parser::{parse_recovering, ParseErrorKind};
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
    let program = melilang::parser::parse(source).unwrap();

    check(&program)
        .unwrap_err()
        .into_iter()
        .map(|error| error.kind)
        .collect()
}

fn first_error(source: &str) -> (usize, usize, String) {
    let diagnostics = compile(source).unwrap_err();
    let first = &diagnostics[0];

    (
        first.span.start.line,
        first.span.start.column,
        first.message.clone(),
    )
}

// ----------------------------------------------------------
// Tokens and parsing
// ----------------------------------------------------------

#[test]
fn test_match_and_case_are_keywords() {
    let kinds: Vec<TokenKind> = tokenize("match case matches cases\n")
        .unwrap()
        .iter()
        .map(|token| token.kind)
        .collect();

    assert_eq!(kinds[0], TokenKind::Match);
    assert_eq!(kinds[1], TokenKind::Case);
    assert_eq!(kinds[2], TokenKind::Identifier);
    assert_eq!(kinds[3], TokenKind::Identifier);
}

#[test]
fn test_parse_a_match() {
    let source = "\
match x:
    case some(n):
        show n
    case none:
        show 0
";

    assert_eq!(
        tree(source),
        "(match x (case some(n) (block (show n))) (case none (block (show 0))))"
    );
}

#[test]
fn test_parse_every_pattern() {
    let source = "\
match r:
    case ok(v):
        show v
    case fail(message):
        show message
match r:
    case ok(_):
        show 1
    case _:
        show 2
";

    assert_eq!(
        tree(source),
        "(match r (case ok(v) (block (show v))) (case fail(message) (block (show message)))) \
         (match r (case ok(_) (block (show 1))) (case _ (block (show 2))))"
    );
}

#[test]
fn test_the_value_may_be_any_expression() {
    assert_eq!(
        tree("match f(1, 2):\n    case _:\n        show 1\n"),
        "(match (call f 1 2) (case _ (block (show 1))))"
    );
}

#[test]
fn test_a_case_can_hold_many_statements_and_nested_matches() {
    let source = "\
match a:
    case some(x):
        match b:
            case some(y):
                show x + y
            case none:
                show x
        show 0
    case none:
        show 1
";

    assert_eq!(
        tree(source),
        "(match a (case some(x) (block (match b (case some(y) (block (show (+ x y)))) (case none (block (show x)))) (show 0))) \
 (case none (block (show 1))))"
    );
}

#[test]
fn test_a_match_needs_a_colon_and_a_block() {
    assert!(matches!(
        err_kind("match x\n    case _:\n        show 1\n"),
        ParseErrorKind::MissingColon { .. }
    ));
    assert!(matches!(
        err_kind("match x:\nshow 1\n"),
        ParseErrorKind::MissingBlock { .. }
    ));
}

#[test]
fn test_a_match_needs_a_case() {
    // `match x:` followed by an indented block that holds something else.
    assert!(matches!(
        err_kind("match x:\n    show 1\n"),
        ParseErrorKind::UnexpectedToken { .. }
    ));
}

#[test]
fn test_a_case_needs_a_pattern_and_a_block() {
    assert!(matches!(
        err_kind("match x:\n    case:\n        show 1\n"),
        ParseErrorKind::UnexpectedToken { .. }
    ));
    assert!(matches!(
        err_kind("match x:\n    case none\n        show 1\n"),
        ParseErrorKind::MissingColon { .. }
    ));
    assert!(matches!(
        err_kind("match x:\n    case none:\n    show 1\n"),
        ParseErrorKind::MissingBlock { .. }
    ));
}

#[test]
fn test_bad_patterns() {
    for source in [
        "match x:\n    case foo(y):\n        show 1\n",
        "match x:\n    case 5:\n        show 1\n",
        "match x:\n    case \"a\":\n        show 1\n",
    ] {
        assert!(
            matches!(
                err_kind(source),
                ParseErrorKind::InvalidPattern { .. } | ParseErrorKind::UnexpectedToken { .. }
            ),
            "source: {source:?}"
        );
    }

    // `foo(y)` reads as a struct pattern, which needs `field: pattern`.
    assert!(matches!(
        err_kind("match x:\n    case foo(y):\n        show 1\n"),
        ParseErrorKind::UnexpectedToken { .. }
    ));
}

#[test]
fn test_a_pattern_needs_a_name_in_parentheses() {
    for source in [
        "match x:\n    case some:\n        show 1\n",
        "match x:\n    case some():\n        show 1\n",
        "match x:\n    case some(1):\n        show 1\n",
        "match x:\n    case some(a, b):\n        show 1\n",
        "match x:\n    case some(a:\n        show 1\n",
    ] {
        assert!(parse_recovering(source).1.len() == 1, "source: {source:?}");
    }
}

#[test]
fn test_case_without_match() {
    assert!(matches!(
        err_kind("case none:\n    show 1\n"),
        ParseErrorKind::InvalidConditionalStructure { .. }
    ));
}

#[test]
fn test_an_empty_match() {
    // A block with no `case` cannot be written: an empty block is already a syntax error.
    assert!(compile("match x:\n").is_err());
}

#[test]
fn test_recovery_reports_each_broken_case() {
    let source = "\
match a:
    case foo(x):
        show 1
    case some(x):
        show x
    case bar:
        show 2
    case none:
        show 3
show 4 +
";
    let (_, errors) = parse_recovering(source);

    assert_eq!(errors.len(), 3, "{errors:?}");
    assert_eq!(errors[0].span.start.line, 2);
    assert_eq!(errors[1].span.start.line, 6);
    assert_eq!(errors[2].span.start.line, 10);
}

#[test]
fn test_a_broken_header_skips_the_whole_match() {
    let source = "match a\n    case none:\n        show 1\n    case _:\n        show 2\nshow 3 +\n";
    let (_, errors) = parse_recovering(source);

    assert_eq!(errors.len(), 2, "{errors:?}");
    assert_eq!(errors[0].span.start.line, 1);
    assert_eq!(errors[1].span.start.line, 6);
}

#[test]
fn test_names_that_were_not_keywords_before() {
    // `matches` and `cases` still work as names.
    assert_eq!(
        run("let matches be 1\nlet cases be 2\nshow matches + cases\n"),
        "3\n"
    );
}

// ----------------------------------------------------------
// Types
// ----------------------------------------------------------

#[test]
fn test_a_complete_match_is_accepted() {
    let option = "let a: Option[i32] be none()\nmatch a:\n    case some(x):\n        show x\n    case none:\n        show 0\n";
    let result = "let r: Result[i32] be ok(1)\nmatch r:\n    case ok(x):\n        show x\n    case fail(m):\n        show m\n";

    assert!(compile(option).is_ok());
    assert!(compile(result).is_ok());
}

#[test]
fn test_the_order_of_cases_does_not_matter() {
    let source = "let a: Option[i32] be none()\nmatch a:\n    case none:\n        show 0\n    case some(x):\n        show x\n";

    assert!(compile(source).is_ok());
}

#[test]
fn test_wildcard_covers_the_rest() {
    assert!(
        compile("let a: Option[i32] be none()\nmatch a:\n    case _:\n        show 0\n").is_ok()
    );
    assert!(compile("let a: Option[i32] be none()\nmatch a:\n    case some(x):\n        show x\n    case _:\n        show 0\n").is_ok());
    assert!(compile("let r: Result[i32] be ok(1)\nmatch r:\n    case fail(m):\n        show m\n    case _:\n        show 0\n").is_ok());
}

#[test]
fn test_a_missing_case_is_reported() {
    assert_eq!(
        type_errors("let a: Option[i32] be none()\nmatch a:\n    case some(x):\n        show x\n"),
        vec![SemanticErrorKind::NonExhaustiveMatch {
            missing: vec!["none"]
        }]
    );
    assert_eq!(
        type_errors("let a: Option[i32] be none()\nmatch a:\n    case none:\n        show 0\n"),
        vec![SemanticErrorKind::NonExhaustiveMatch {
            missing: vec!["some(value)"]
        }]
    );
    assert_eq!(
        type_errors("let r: Result[i32] be ok(1)\nmatch r:\n    case ok(x):\n        show x\n"),
        vec![SemanticErrorKind::NonExhaustiveMatch {
            missing: vec!["fail(message)"]
        }]
    );
}

#[test]
fn test_the_missing_case_message_tells_how_to_fix_it() {
    let (line, _, message) =
        first_error("let a: Option[i32] be none()\nmatch a:\n    case some(x):\n        show x\n");

    assert_eq!(line, 2);
    assert_eq!(
        message,
        "this match does not cover every possibility; add `case none:` or `case _:`"
    );
}

#[test]
fn test_only_matching_on_option_and_result() {
    for (source, found) in [
        ("match 5:\n    case _:\n        show 1\n", Type::I32),
        ("match \"a\":\n    case _:\n        show 1\n", Type::String),
        (
            "match [1]:\n    case _:\n        show 1\n",
            Type::Array(Box::new(Type::I32), 1),
        ),
        ("match true:\n    case _:\n        show 1\n", Type::Bool),
    ] {
        assert_eq!(
            type_errors(source),
            vec![SemanticErrorKind::NotMatchable { found }],
            "source: {source:?}"
        );
    }
}

#[test]
fn test_a_pattern_must_fit_the_type() {
    assert_eq!(
        type_errors("let a: Option[i32] be none()\nmatch a:\n    case ok(x):\n        show x\n    case none:\n        show 0\n"),
        vec![
            SemanticErrorKind::NonExhaustiveMatch {
                missing: vec!["some(value)"]
            },
            SemanticErrorKind::PatternTypeMismatch {
                pattern: "ok(...)",
                found: Type::Option(Box::new(Type::I32))
            }
        ]
    );
    assert!(matches!(
        type_errors("let r: Result[i32] be ok(1)\nmatch r:\n    case some(x):\n        show x\n    case _:\n        show 0\n")[..],
        [SemanticErrorKind::PatternTypeMismatch { pattern: "some(...)", .. }]
    ));
    assert!(matches!(
        type_errors("let r: Result[i32] be ok(1)\nmatch r:\n    case none:\n        show 0\n    case _:\n        show 1\n")[..],
        [SemanticErrorKind::PatternTypeMismatch { pattern: "none", .. }]
    ));
}

#[test]
fn test_repeated_and_unreachable_cases() {
    assert_eq!(
        type_errors("let a: Option[i32] be none()\nmatch a:\n    case some(x):\n        show x\n    case some(y):\n        show y\n    case none:\n        show 0\n"),
        vec![SemanticErrorKind::UnreachableCase]
    );
    assert_eq!(
        type_errors("let a: Option[i32] be none()\nmatch a:\n    case _:\n        show 0\n    case none:\n        show 1\n"),
        vec![SemanticErrorKind::UnreachableCase]
    );
    assert_eq!(
        type_errors("let a: Option[i32] be none()\nmatch a:\n    case _:\n        show 0\n    case _:\n        show 1\n"),
        vec![SemanticErrorKind::UnreachableCase]
    );
    // A wildcard after both cases has nothing left to cover.
    assert_eq!(
        type_errors("let a: Option[i32] be none()\nmatch a:\n    case some(x):\n        show x\n    case none:\n        show 0\n    case _:\n        show 1\n"),
        vec![SemanticErrorKind::UnreachableCase]
    );
}

#[test]
fn test_bound_names_have_the_inner_type() {
    let source = "\
let a: Option[i32] be some(1)
let r: Result[f32] be ok(1.5)
match a:
    case some(n):
        let x: i32 be n
    case none:
        show 0
match r:
    case ok(v):
        let y: f32 be v
    case fail(m):
        let z: String be m
";

    assert!(compile(source).is_ok());
    assert!(!type_errors(
        "let a: Option[i32] be some(1)\nmatch a:\n    case some(n):\n        let s: String be n\n    case none:\n        show 0\n"
    )
    .is_empty());
}

#[test]
fn test_bound_names_are_only_known_in_their_case() {
    assert_eq!(
        type_errors("let a: Option[i32] be some(1)\nmatch a:\n    case some(n):\n        show n\n    case none:\n        show n\n"),
        vec![SemanticErrorKind::UndefinedName {
            name: "n".to_string()
        }]
    );
    assert_eq!(
        type_errors("let a: Option[i32] be some(1)\nmatch a:\n    case some(n):\n        show 1\n    case none:\n        show 2\nshow n\n"),
        vec![SemanticErrorKind::UndefinedName {
            name: "n".to_string()
        }]
    );
}

#[test]
fn test_bound_names_cannot_be_assigned() {
    assert_eq!(
        type_errors("let a: Option[i32] be some(1)\nmatch a:\n    case some(n):\n        set n to 2\n    case none:\n        show 0\n"),
        vec![SemanticErrorKind::AssignToImmutable {
            name: "n".to_string()
        }]
    );
}

#[test]
fn test_a_bound_name_cannot_be_declared_again_in_its_case() {
    assert!(matches!(
        type_errors("let a: Option[i32] be some(1)\nmatch a:\n    case some(n):\n        let n be 2\n    case none:\n        show 0\n")[..],
        [SemanticErrorKind::AlreadyDeclared { .. }]
    ));
}

#[test]
fn test_a_bound_name_may_hide_an_outer_one() {
    let source = "let n be \"outer\"\nlet a: Option[i32] be some(1)\nmatch a:\n    case some(n):\n        let x: i32 be n\n    case none:\n        show n\n";

    assert!(compile(source).is_ok());
}

#[test]
fn test_the_underscore_binds_nothing() {
    assert_eq!(
        type_errors("let a: Option[i32] be some(1)\nmatch a:\n    case some(_):\n        show _\n    case none:\n        show 0\n"),
        vec![SemanticErrorKind::UndefinedName {
            name: "_".to_string()
        }]
    );
}

#[test]
fn test_errors_inside_the_value_and_the_cases_are_all_reported() {
    let source = "let a: Option[i32] be some(1)\nmatch a:\n    case some(n):\n        show missing\n    case none:\n        show 1 + \"a\"\n";

    assert_eq!(
        type_errors(source).len(),
        1,
        "name errors stop the type check"
    );
    assert_eq!(
        type_errors("match nothing:\n    case _:\n        show 1\n"),
        vec![SemanticErrorKind::UndefinedName {
            name: "nothing".to_string()
        }]
    );
}

#[test]
fn test_break_and_continue_inside_a_case() {
    let source = "\
let a: Option[i32] be some(1)
repeat for each i in 0..3:
    match a:
        case some(n):
            when i is equal to 1:
                break
        case none:
            continue
";

    assert!(compile(source).is_ok());
    assert_eq!(
        type_errors("let a: Option[i32] be some(1)\nmatch a:\n    case _:\n        break\n"),
        vec![SemanticErrorKind::BreakOutsideLoop]
    );
}

#[test]
fn test_return_inside_a_case() {
    let source = "\
define function f(o: Option[i32]) returns i32:
    match o:
        case some(n):
            return n
        case none:
            return 0
";

    assert!(compile(source).is_ok());
    assert!(!type_errors("define function f(o: Option[i32]) returns i32:\n    match o:\n        case some(n):\n            return \"x\"\n        case none:\n            return 0\n").is_empty());
}

#[test]
fn test_match_on_something_unknown_does_not_cascade() {
    // The bad type is reported once; the cases are not blamed for it.
    let source = "let a: Option[nonsense] be none()\nmatch a:\n    case some(x):\n        show x\n    case none:\n        show 0\n";
    let errors = type_errors(source);

    assert_eq!(errors.len(), 1, "{errors:?}");
}

// ----------------------------------------------------------
// Running
// ----------------------------------------------------------

#[test]
fn test_the_matching_case_runs() {
    let source = "\
define function show_it(o: Option[i32]):
    match o:
        case some(n):
            show f\"some {n}\"
        case none:
            show \"none\"

show_it(some(5))
show_it(none())
";

    assert_eq!(run(source), "some 5\nnone\n");
}

#[test]
fn test_result_cases() {
    let source = "\
define function report(r: Result[i32]):
    match r:
        case ok(v):
            show f\"ok {v}\"
        case fail(message):
            show f\"failed: {message}\"

report(ok(3))
report(fail(\"disk full\"))
";

    assert_eq!(run(source), "ok 3\nfailed: disk full\n");
}

#[test]
fn test_the_first_matching_case_runs_only() {
    let source = "\
let a: Option[i32] be some(1)
match a:
    case some(n):
        show \"first\"
    case _:
        show \"second\"
";

    assert_eq!(run(source), "first\n");
}

#[test]
fn test_the_value_is_evaluated_once() {
    let source = "\
define function noisy() returns Option[i32]:
    show \"evaluated\"
    return some(7)

match noisy():
    case some(n):
        show n
    case none:
        show 0
";

    assert_eq!(run(source), "evaluated\n7\n");
}

#[test]
fn test_bound_values_are_copies() {
    let source = "\
var xs: List[i32] be [1, 2]
let o: Option[List[i32]] be some(xs)
append(xs, 3)
match o:
    case some(list):
        show list
    case none:
        show 0
show xs
";

    assert_eq!(run(source), "[1, 2]\n[1, 2, 3]\n");
}

#[test]
fn test_wildcard_and_underscore() {
    let source = "\
match some(4):
    case some(_):
        show \"has a value\"
    case none:
        show \"empty\"
let r: Result[i32] be fail(\"x\")
match r:
    case ok(_):
        show \"yes\"
    case _:
        show \"no\"
";

    assert_eq!(run(source), "has a value\nno\n");
}

#[test]
fn test_return_break_and_continue_in_cases() {
    let source = "\
define function first_even(xs: List[i32]) returns Option[i32]:
    repeat for each x in xs:
        match some(x % 2):
            case some(remainder):
                when remainder is equal to 0:
                    return some(x)
            case none:
                show \"never\"
    return none()

show first_even([1, 3, 4, 6])
show first_even([1, 3])

var total be 0
repeat for each i in 0..10:
    match some(i):
        case some(n):
            when n is equal to 2:
                continue
            when n is equal to 5:
                break
            set total to total + n
        case none:
            show \"never\"
show total
";

    assert_eq!(run(source), "some(4)\nnone\n8\n");
}

#[test]
fn test_nested_matches() {
    let source = "\
define function add(a: Option[i32], b: Option[i32]) returns Option[i32]:
    match a:
        case some(x):
            match b:
                case some(y):
                    return some(x + y)
                case none:
                    return none()
        case none:
            return none()

show add(some(1), some(2))
show add(some(1), none())
show add(none(), some(2))
";

    assert_eq!(run(source), "some(3)\nnone\nnone\n");
}

#[test]
fn test_match_on_a_nested_option() {
    let source = "\
let a: Option[Option[i32]] be some(none())
match a:
    case some(inner):
        match inner:
            case some(n):
                show n
            case none:
                show \"inner none\"
    case none:
        show \"outer none\"
";

    assert_eq!(run(source), "inner none\n");
}

#[test]
fn test_match_with_the_try_functions() {
    let source = "\
define function describe(text: String):
    match try_to_i32(text):
        case some(n):
            show f\"{text} is the number {n}\"
        case none:
            show f\"{text} is not a number\"

describe(\"42\")
describe(\"abc\")
";

    assert_eq!(run(source), "42 is the number 42\nabc is not a number\n");
}

#[test]
fn test_match_on_files() {
    let source = "\
match try_read_file(\"definitely_no_such_file.txt\"):
    case ok(content):
        show content
    case fail(message):
        show length(message) > 0
";

    // `>` is not MeliLang; this is an error, not a crash.
    assert!(compile(source).is_err());

    let fixed = source.replace("length(message) > 0", "length(message) is greater than 0");

    assert_eq!(run(&fixed), "true\n");
}

#[test]
fn test_match_inside_a_loop_over_options() {
    let source = "\
let xs: List[Option[i32]] be [some(1), none(), some(3)]
var total be 0
repeat for each item in xs:
    match item:
        case some(n):
            set total to total + n
        case none:
            set total to total + 100
show total
";

    assert_eq!(run(source), "104\n");
}

#[test]
fn test_a_function_call_inside_a_case_sees_the_right_scope() {
    let source = "\
define function double(n: i32) returns i32:
    return n * 2

match some(4):
    case some(n):
        show double(n)
    case none:
        show 0
";

    assert_eq!(run(source), "8\n");
}

#[test]
fn test_an_unwrap_error_is_still_possible_but_not_needed() {
    let message = runtime_error("let o: Option[i32] be none()\nshow unwrap(o)\n");

    assert!(message.contains("unwrap"), "message: {message}");
}