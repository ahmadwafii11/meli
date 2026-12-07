// `break` and `continue`: tokens, parsing, name resolution and running.

mod common;

use common::{err_kind, tree};
use melilang::driver::{compile, run_source};
use melilang::lexer::{tokenize, TokenKind};
use melilang::parser::{parse_recovering, ParseErrorKind};
use melilang::semantic::{analyze, SemanticErrorKind};

fn run(source: &str) -> String {
    let mut output = Vec::new();

    if let Err(error) = run_source(source, &mut output) {
        panic!("program failed: {error:?}\nsource: {source:?}");
    }

    String::from_utf8(output).unwrap()
}

fn kinds(source: &str) -> Vec<SemanticErrorKind> {
    let program = melilang::parser::parse(source).unwrap();

    analyze(&program)
        .unwrap_err()
        .into_iter()
        .map(|error| error.kind)
        .collect()
}

// ----------------------------------------------------------
// Tokens and parsing
// ----------------------------------------------------------

#[test]
fn test_break_and_continue_are_keywords() {
    let kinds: Vec<TokenKind> = tokenize("break continue\n")
        .unwrap()
        .iter()
        .map(|token| token.kind)
        .collect();

    assert_eq!(&kinds[..2], &[TokenKind::Break, TokenKind::Continue]);
}

#[test]
fn test_keywords_are_whole_words() {
    // Longer words that merely start with a keyword are plain identifiers.
    assert_eq!(tree("let breaker be 1\n"), "(let breaker 1)");
    assert_eq!(tree("let continued be 1\n"), "(let continued 1)");
}

#[test]
fn test_a_keyword_cannot_be_a_name() {
    assert!(compile("let break be 1\n").is_err());
    assert!(compile("define function continue():\n    return\n").is_err());
}

#[test]
fn test_parse_break_and_continue() {
    assert_eq!(
        tree("repeat while true:\n    break\n"),
        "(while true (block (break)))"
    );
    assert_eq!(
        tree("repeat for each i in 0..3:\n    continue\n"),
        "(for i (range 0 3) (block (continue)))"
    );
}

#[test]
fn test_break_inside_a_conditional_inside_a_loop() {
    assert_eq!(
        tree(
            "repeat while true:\n    when true:\n        break\n    otherwise:\n        continue\n"
        ),
        "(while true (block (if (when true (block (break))) (otherwise (block (continue))))))"
    );
}

#[test]
fn test_break_takes_no_arguments() {
    assert!(matches!(
        err_kind("repeat while true:\n    break 1\n"),
        ParseErrorKind::MissingNewline { .. }
    ));
    assert!(matches!(
        err_kind("repeat while true:\n    continue x\n"),
        ParseErrorKind::MissingNewline { .. }
    ));
}

#[test]
fn test_break_is_not_an_expression() {
    assert!(parse_recovering("let x be break\n").1.len() == 1);
}

// ----------------------------------------------------------
// Where they may appear
// ----------------------------------------------------------

#[test]
fn test_break_and_continue_outside_a_loop() {
    assert_eq!(kinds("break\n"), vec![SemanticErrorKind::BreakOutsideLoop]);
    assert_eq!(
        kinds("continue\n"),
        vec![SemanticErrorKind::ContinueOutsideLoop]
    );
    assert_eq!(
        kinds("when true:\n    break\n"),
        vec![SemanticErrorKind::BreakOutsideLoop]
    );
}

#[test]
fn test_a_loop_does_not_reach_into_a_function_definition() {
    let source = "\
repeat for each i in 0..3:
    define function f():
        break
    show i
";

    assert_eq!(kinds(source), vec![SemanticErrorKind::BreakOutsideLoop]);
}

#[test]
fn test_a_function_may_have_its_own_loop() {
    let source = "\
define function f():
    repeat while true:
        break

repeat for each i in 0..2:
    f()
";

    assert!(compile(source).is_ok());
}

#[test]
fn test_after_a_loop_is_outside_again() {
    let source = "repeat while false:\n    break\nbreak\n";

    assert_eq!(kinds(source), vec![SemanticErrorKind::BreakOutsideLoop]);
}

#[test]
fn test_the_loop_header_is_not_inside_the_loop() {
    // The iterable and the condition run before the first round, outside the body.
    assert!(compile("repeat while true:\n    break\n").is_ok());
}

#[test]
fn test_break_in_nested_loops_and_conditionals_is_fine() {
    let source = "\
repeat for each i in 0..3:
    repeat while true:
        when i is equal to 1:
            continue
        break
";

    assert!(compile(source).is_ok());
}

#[test]
fn test_each_misuse_is_reported() {
    assert_eq!(
        kinds("break\ncontinue\nshow 1\nbreak\n"),
        vec![
            SemanticErrorKind::BreakOutsideLoop,
            SemanticErrorKind::ContinueOutsideLoop,
            SemanticErrorKind::BreakOutsideLoop,
        ]
    );
}

// ----------------------------------------------------------
// Running
// ----------------------------------------------------------

#[test]
fn test_break_leaves_a_for_loop() {
    let source = "repeat for each i in 0..10:\n    when i is equal to 3:\n        break\n    show i\nshow \"done\"\n";

    assert_eq!(run(source), "0\n1\n2\ndone\n");
}

#[test]
fn test_continue_skips_the_rest_of_the_round() {
    let source =
        "repeat for each i in 0..5:\n    when i % 2 is equal to 0:\n        continue\n    show i\n";

    assert_eq!(run(source), "1\n3\n");
}

#[test]
fn test_break_leaves_an_endless_while_loop() {
    let source = "\
var n be 0
repeat while true:
    set n to n + 1
    when n is equal to 4:
        break
show n
";

    assert_eq!(run(source), "4\n");
}

#[test]
fn test_continue_in_a_while_loop_checks_the_condition_again() {
    let source = "\
var n be 0
var shown be 0
repeat while n is less than 6:
    set n to n + 1
    when n % 3 is not equal to 0:
        continue
    set shown to shown + 1
    show n
show shown
";

    assert_eq!(run(source), "3\n6\n2\n");
}

#[test]
fn test_break_only_leaves_the_innermost_loop() {
    let source = "\
repeat for each i in 0..3:
    repeat for each j in 0..3:
        when j is equal to 1:
            break
        show i * 10 + j
";

    assert_eq!(run(source), "0\n10\n20\n");
}

#[test]
fn test_continue_only_affects_the_innermost_loop() {
    let source = "\
repeat for each i in 0..2:
    repeat for each j in 0..3:
        when j is equal to 1:
            continue
        show i * 10 + j
    show 100 + i
";

    assert_eq!(run(source), "0\n2\n100\n10\n12\n101\n");
}

#[test]
fn test_break_in_an_otherwise_branch() {
    let source = "\
repeat for each i in 0..5:
    when i is less than 2:
        show i
    otherwise:
        break
";

    assert_eq!(run(source), "0\n1\n");
}

#[test]
fn test_loop_over_an_array_with_break_and_continue() {
    let source = "\
let xs: Array[i32, 5] be [4, 8, 15, 16, 23]
var total be 0
repeat for each x in xs:
    when x is equal to 8:
        continue
    when x is greater than 16:
        break
    set total to total + x
show total
";

    assert_eq!(run(source), "35\n");
}

#[test]
fn test_return_inside_a_loop_still_returns() {
    let source = "\
define function first_over(limit: i32) returns i32:
    repeat for each i in 0..100:
        when i * i is greater than limit:
            return i
    return -1

show first_over(50)
";

    assert_eq!(run(source), "8\n");
}

#[test]
fn test_break_does_not_leave_the_function_loop_of_the_caller() {
    let source = "\
define function count_to(limit: i32) returns i32:
    var n be 0
    repeat while true:
        set n to n + 1
        when n is equal to limit:
            break
    return n

repeat for each i in 1..4:
    show count_to(i)
";

    assert_eq!(run(source), "1\n2\n3\n");
}

#[test]
fn test_break_on_the_first_round_and_the_last_round() {
    assert_eq!(
        run("repeat for each i in 0..3:\n    break\nshow 1\n"),
        "1\n"
    );
    assert_eq!(
        run("repeat for each i in 0..3:\n    when i is equal to 2:\n        break\n    show i\n"),
        "0\n1\n"
    );
}

#[test]
fn test_the_loop_variable_is_fresh_after_continue() {
    let source = "\
var seen be 0
repeat for each i in 0..4:
    let doubled be i * 2
    when i is equal to 1:
        continue
    set seen to seen + doubled
show seen
";

    assert_eq!(run(source), "10\n");
}

#[test]
fn test_a_huge_range_can_be_cut_short() {
    // The range is never stored, so an early break is instant.
    let source = "repeat for each i in 0..2000000000:\n    when i is equal to 3:\n        break\nshow \"ok\"\n";

    assert_eq!(run(source), "ok\n");
}

#[test]
fn test_prime_search_with_break() {
    let source = "\
define function is_prime(n: i32) returns bool:
    when n is less than 2:
        return false
    var divisor be 2
    var prime be true
    repeat while divisor * divisor is at most n:
        when n % divisor is equal to 0:
            set prime to false
            break
        set divisor to divisor + 1
    return prime

repeat for each n in 2..30:
    when not is_prime(n):
        continue
    show n
";

    assert_eq!(run(source), "2\n3\n5\n7\n11\n13\n17\n19\n23\n29\n");
}