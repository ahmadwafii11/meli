mod common;

use common::stmt;
use melilang::parser::{parse, parse_recovering, ParseError, ParseErrorKind, MAX_ERRORS};

// The lines that have an error, in order.
fn error_lines(source: &str) -> Vec<usize> {
    parse_recovering(source)
        .1
        .iter()
        .map(|error| error.span.start.line)
        .collect()
}

fn errors(source: &str) -> Vec<ParseError> {
    parse_recovering(source).1
}

// The statements that survived, printed one after another.
fn kept(source: &str) -> Vec<String> {
    parse_recovering(source)
        .0
        .statements
        .iter()
        .map(stmt)
        .collect()
}

// ----------------------------------------------------------
// Several errors at once
// ----------------------------------------------------------

#[test]
fn test_every_broken_statement_is_reported() {
    assert_eq!(
        error_lines("let a be\nshow 1 +\nlet c be )\n"),
        vec![1, 2, 3]
    );
}

#[test]
fn test_good_statements_between_errors_are_kept() {
    let source = "let a be\nshow 1\nshow 2 +\nlet b be 3\n";

    assert_eq!(error_lines(source), vec![1, 3]);
    assert_eq!(kept(source), vec!["(show 1)", "(let b 3)"]);
}

#[test]
fn test_a_valid_program_has_no_errors_and_the_same_tree() {
    let source = "\
use ml
define function f(x: i32) returns i32:
    when x is greater than 0:
        return x
    return 0

repeat for each i in 0..3:
    show f(i)
";
    let strict = parse(source).unwrap();
    let (program, found) = parse_recovering(source);

    assert!(found.is_empty());
    assert_eq!(program, strict);
}

#[test]
fn test_the_strict_parser_still_stops_at_the_first_error() {
    let error = parse("let a be\nlet b be\n").unwrap_err();

    assert_eq!(error.span.start.line, 1);
}

#[test]
fn test_errors_are_in_source_order() {
    let found = errors("show )\nlet x be $\nshow 1 +\n");
    let offsets: Vec<usize> = found.iter().map(|e| e.span.start.offset).collect();
    let mut sorted = offsets.clone();

    sorted.sort_unstable();

    assert_eq!(offsets, sorted);
    assert_eq!(found.len(), 3);
}

// ----------------------------------------------------------
// Blocks
// ----------------------------------------------------------

#[test]
fn test_an_error_inside_a_block_keeps_the_rest_of_the_block() {
    let source = "\
define function f():
    show 1 +
    show 2
    let a be
    show 3
show 4
";

    assert_eq!(error_lines(source), vec![2, 4]);

    // The function itself is still parsed, with the three good statements.
    let kept = kept(source);

    assert_eq!(kept.len(), 2);
    assert!(kept[0].contains("(show 2)") && kept[0].contains("(show 3)"));
    assert_eq!(kept[1], "(show 4)");
}

#[test]
fn test_errors_in_nested_blocks() {
    let source = "\
repeat for each i in 0..3:
    when i is equal to 1:
        show )
    show i
show 9 +
";

    assert_eq!(error_lines(source), vec![3, 5]);
}

#[test]
fn test_a_broken_header_skips_its_block_without_more_errors() {
    let source = "when :\n    show )\n    show (\nshow 1\n";

    assert_eq!(error_lines(source), vec![1]);
    assert_eq!(kept(source), vec!["(show 1)"]);
}

#[test]
fn test_a_missing_colon_skips_the_block() {
    let source = "repeat while true\n    show 1\n    show 2\nshow 3\n";

    assert_eq!(error_lines(source), vec![1]);
    assert_eq!(kept(source), vec!["(show 3)"]);
}

#[test]
fn test_a_broken_function_header_skips_the_body() {
    let source = "define function f(x: i32 returns i32:\n    return x\nshow f(1)\n";

    assert_eq!(error_lines(source), vec![1]);
    assert_eq!(kept(source), vec!["(show (call f 1))"]);
}

#[test]
fn test_a_missing_block_keeps_the_next_line() {
    // The header ends the line, but nothing is indented under it.
    let source = "when true:\nshow 1\n";
    let found = errors(source);

    assert_eq!(found.len(), 1);
    assert!(matches!(found[0].kind, ParseErrorKind::MissingBlock { .. }));
    assert_eq!(kept(source), vec!["(show 1)"]);
}

#[test]
fn test_otherwise_errors() {
    let source = "\
when true:
    show 1
otherwise:
    show 2
otherwise:
    show 3
show 4
";

    assert_eq!(error_lines(source), vec![5]);
    assert_eq!(kept(source), vec!["(show 4)"]);
    assert_eq!(error_lines("otherwise:\n    show 1\nshow 2\n"), vec![1]);
}

#[test]
fn test_a_stray_indent_skips_its_block() {
    let source = "show 1\n    show 2\n    show 3\nshow 4\n";
    let found = errors(source);

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].kind, ParseErrorKind::UnexpectedIndent);
    assert_eq!(kept(source), vec!["(show 1)", "(show 4)"]);
}

#[test]
fn test_a_file_that_ends_inside_a_broken_block() {
    assert_eq!(error_lines("when :\n    show 1"), vec![1]);
    assert_eq!(error_lines("show 1\n    show 2"), vec![2]);
}

// ----------------------------------------------------------
// Lexical errors
// ----------------------------------------------------------

#[test]
fn test_several_lexical_errors_are_collected() {
    let found = errors("let a be $\nlet b be \"open\nlet c be 1.2.3\nshow 1\n");

    assert_eq!(found.len(), 3);
    assert!(found
        .iter()
        .all(|error| matches!(error.kind, ParseErrorKind::Lexical(_))));
}

#[test]
fn test_a_lexical_error_is_reported_once() {
    // The statement is also broken after the bad token is gone; that is not reported again.
    assert_eq!(error_lines("let a be $\n"), vec![1]);
    assert_eq!(error_lines("show \"open\n"), vec![1]);
}

#[test]
fn test_lexical_and_syntax_errors_together() {
    assert_eq!(
        error_lines("show $\nshow 1 +\nlet c be 2 $ 3\n"),
        vec![1, 2, 3]
    );
}

#[test]
fn test_an_indentation_error_does_not_stop_the_scan() {
    let source = "when true:\n        show 1\n    show 2\nshow )\n";
    let found = errors(source);

    assert!(found.iter().any(|error| error.span.start.line == 4));
}

// ----------------------------------------------------------
// One mistake, one error
// ----------------------------------------------------------

#[test]
fn test_one_mistake_is_one_error() {
    for source in [
        "let a be b c d\n",
        "show 1 2 3\n",
        "set x to\n",
        "define function f(:\n    show 1\n",
        "show f(1,\n",
        "let x: be 1\n",
        "when\n    show 1\n",
    ] {
        assert_eq!(errors(source).len(), 1, "source: {source:?}");
    }
}

// ----------------------------------------------------------
// The limit
// ----------------------------------------------------------

#[test]
fn test_at_most_twenty_errors_and_a_note() {
    let source = "show )\n".repeat(30);
    let found = errors(&source);

    assert_eq!(found.len(), MAX_ERRORS + 1);
    assert_eq!(
        found.last().unwrap().kind,
        ParseErrorKind::TooManyErrors { limit: MAX_ERRORS }
    );
    assert!(found[..MAX_ERRORS]
        .iter()
        .all(|error| !matches!(error.kind, ParseErrorKind::TooManyErrors { .. })));
}

#[test]
fn test_exactly_twenty_errors_has_no_note() {
    let found = errors(&"show )\n".repeat(MAX_ERRORS));

    assert_eq!(found.len(), MAX_ERRORS);
}

#[test]
fn test_many_lexical_errors_are_limited_too() {
    let found = errors(&"let a be $\n".repeat(40));

    assert_eq!(found.len(), MAX_ERRORS + 1);
}

// ----------------------------------------------------------
// Termination
// ----------------------------------------------------------

#[test]
fn test_garbage_always_terminates() {
    let pieces = [
        "show ",
        "let ",
        "when ",
        "define ",
        "function ",
        "(",
        ")",
        "[",
        "]",
        ":",
        ",",
        "\n",
        "    ",
        "\t",
        "\"",
        "'",
        "$",
        "1",
        "x",
        "otherwise",
        "repeat ",
        "for each ",
        "in ",
        "return ",
        "..",
        "@",
        "# c\n",
        "be ",
        "to ",
        "set ",
        "use ",
        "returns ",
    ];

    // A small deterministic generator, so the test never changes between runs.
    let mut seed: u64 = 12345;
    let mut next = move || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);

        (seed >> 33) as usize
    };

    for _ in 0..3000 {
        let length = next() % 14 + 1;
        let source: String = (0..length).map(|_| pieces[next() % pieces.len()]).collect();
        let (_, found) = parse_recovering(&source);

        assert!(found.len() <= MAX_ERRORS + 1, "source: {source:?}");
    }
}

#[test]
fn test_a_valid_part_after_garbage_is_found() {
    let source = ")(\n]\nshow 1\n";

    assert!(kept(source).contains(&"(show 1)".to_string()));
}