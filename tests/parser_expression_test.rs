mod common;

use common::{e, err, err_kind};
use melilang::ast::*;
use melilang::parser::{parse, ParseErrorKind};

// ----------------------------------------------------------
// Literals and identifiers
// ----------------------------------------------------------

#[test]
fn test_literals() {
    assert_eq!(e("42"), "42");
    assert_eq!(e("3.5"), "3.5");
    assert_eq!(e("1e3"), "1000.0");
    assert_eq!(e("true"), "true");
    assert_eq!(e("false"), "false");
    assert_eq!(e("x"), "x");
}

#[test]
fn test_string_escapes_are_decoded() {
    assert_eq!(e(r#""a\nb""#), r#""a\nb""#);
    assert_eq!(e(r#""say \"hi\"""#), r#""say \"hi\"""#);

    let program = parse(r#""a\tb\\c""#).unwrap();
    let Statement::Expression(s) = &program.statements[0] else {
        panic!()
    };
    let Expression::Literal(l) = &s.expression else {
        panic!()
    };
    assert_eq!(l.value, Literal::String("a\tb\\c".to_string()));
}

#[test]
fn test_char_literals_are_decoded() {
    for (source, expected) in [
        ("'M'", 'M'),
        (r"'\n'", '\n'),
        (r"'\''", '\''),
        (r"'\0'", '\0'),
    ] {
        let program = parse(source).unwrap();
        let Statement::Expression(s) = &program.statements[0] else {
            panic!()
        };
        let Expression::Literal(l) = &s.expression else {
            panic!()
        };
        assert_eq!(l.value, Literal::Char(expected), "source: {source:?}");
    }
}

#[test]
fn test_integer_limits() {
    assert_eq!(e("9223372036854775807"), "9223372036854775807");
    assert_eq!(
        err_kind("9223372036854775808"),
        ParseErrorKind::IntegerOutOfRange
    );
}

#[test]
fn test_float_out_of_range() {
    assert_eq!(err_kind("1e999"), ParseErrorKind::FloatOutOfRange);
}

// ----------------------------------------------------------
// Precedence and associativity
// ----------------------------------------------------------

#[test]
fn test_multiplication_binds_tighter_than_addition() {
    assert_eq!(e("1 + 2 * 3"), "(+ 1 (* 2 3))");
    assert_eq!(e("1 * 2 + 3"), "(+ (* 1 2) 3)");
}

#[test]
fn test_arithmetic_is_left_associative() {
    assert_eq!(e("1 - 2 - 3"), "(- (- 1 2) 3)");
    assert_eq!(e("8 / 4 / 2"), "(/ (/ 8 4) 2)");
    assert_eq!(e("a * b % c"), "(% (* a b) c)");
}

#[test]
fn test_matrix_multiply_has_multiplicative_precedence() {
    assert_eq!(e("a @ b + c"), "(+ (@ a b) c)");
    assert_eq!(e("a @ b @ c"), "(@ (@ a b) c)");
}

#[test]
fn test_grouping_is_kept_in_the_tree() {
    assert_eq!(e("(1 + 2) * 3"), "(* (group (+ 1 2)) 3)");
    assert_eq!(e("((x))"), "(group (group x))");
}

#[test]
fn test_unary_minus() {
    assert_eq!(e("-x"), "(neg x)");
    assert_eq!(e("- -x"), "(neg (neg x))");
    assert_eq!(e("-x * y"), "(* (neg x) y)");
    assert_eq!(e("a - -b"), "(- a (neg b))");
}

#[test]
fn test_not_binds_tighter_than_comparison() {
    assert_eq!(e("not x"), "(not x)");
    assert_eq!(e("not not x"), "(not (not x))");
    assert_eq!(e("not x is equal to y"), "(eq (not x) y)");
    assert_eq!(e("not (x is equal to y)"), "(not (group (eq x y)))");
}

#[test]
fn test_logical_precedence() {
    assert_eq!(e("a or b and c"), "(or a (and b c))");
    assert_eq!(e("a and b or c"), "(or (and a b) c)");
    assert_eq!(e("a or b or c"), "(or (or a b) c)");
}

#[test]
fn test_comparison_binds_tighter_than_logical() {
    assert_eq!(
        e("x is greater than 1 and y is less than 2"),
        "(and (gt x 1) (lt y 2))"
    );
    assert_eq!(e("a or b is equal to c"), "(or a (eq b c))");
}

#[test]
fn test_arithmetic_binds_tighter_than_comparison() {
    assert_eq!(e("a + 1 is equal to b * 2"), "(eq (+ a 1) (* b 2))");
}

#[test]
fn test_all_comparison_operators() {
    assert_eq!(e("a is equal to b"), "(eq a b)");
    assert_eq!(e("a is not equal to b"), "(ne a b)");
    assert_eq!(e("a is greater than b"), "(gt a b)");
    assert_eq!(e("a is less than b"), "(lt a b)");
    assert_eq!(e("a is at least b"), "(ge a b)");
    assert_eq!(e("a is at most b"), "(le a b)");
}

// ----------------------------------------------------------
// Ranges
// ----------------------------------------------------------

#[test]
fn test_range() {
    assert_eq!(e("0..10"), "(range 0 10)");
    assert_eq!(e("a..b"), "(range a b)");
}

#[test]
fn test_range_sides_are_additive_expressions() {
    assert_eq!(e("0..n + 1"), "(range 0 (+ n 1))");
    assert_eq!(e("a + 1..b * 2"), "(range (+ a 1) (* b 2))");
}

#[test]
fn test_range_binds_tighter_than_comparison() {
    assert_eq!(e("x is equal to 1..3"), "(eq x (range 1 3))");
    assert_eq!(e("1..3 is equal to x"), "(eq (range 1 3) x)");
}

#[test]
fn test_range_is_not_inclusive() {
    let program = parse("0..10").unwrap();
    let Statement::Expression(s) = &program.statements[0] else {
        panic!()
    };
    let Expression::Range(r) = &s.expression else {
        panic!()
    };
    assert!(!r.inclusive);
}

#[test]
fn test_chained_range_is_an_error() {
    assert_eq!(err_kind("1..2..3"), ParseErrorKind::ChainedRange);
}

#[test]
fn test_chained_comparison_is_an_error() {
    assert_eq!(
        err_kind("a is less than b is less than c"),
        ParseErrorKind::ChainedComparison
    );
    assert_eq!(
        err_kind("a is equal to b is equal to c"),
        ParseErrorKind::ChainedComparison
    );
}

#[test]
fn test_comparison_with_parentheses_is_not_chained() {
    assert_eq!(
        e("(a is less than b) is equal to c"),
        "(eq (group (lt a b)) c)"
    );
}

// ----------------------------------------------------------
// Calls and arrays
// ----------------------------------------------------------

#[test]
fn test_function_calls() {
    assert_eq!(e("f()"), "(call f)");
    assert_eq!(e("f(1)"), "(call f 1)");
    assert_eq!(e("f(1, x + 2, g(3))"), "(call f 1 (+ x 2) (call g 3))");
}

#[test]
fn test_chained_calls() {
    assert_eq!(e("f(1)(2)"), "(call (call f 1) 2)");
}

#[test]
fn test_call_binds_tighter_than_unary() {
    assert_eq!(e("-f(x)"), "(neg (call f x))");
    assert_eq!(e("f(x) + 1"), "(+ (call f x) 1)");
}

#[test]
fn test_indexing() {
    assert_eq!(e("xs[0]"), "(index xs 0)");
    assert_eq!(e("xs[i + 1]"), "(index xs (+ i 1))");
    assert_eq!(e("m[0][1]"), "(index (index m 0) 1)");
    assert_eq!(e("xs[ys[0]]"), "(index xs (index ys 0))");
}

#[test]
fn test_indexing_works_on_any_postfix_target() {
    assert_eq!(e("f(x)[2]"), "(index (call f x) 2)");
    assert_eq!(e("[1, 2][0]"), "(index (array 1 2) 0)");
    assert_eq!(e("(xs)[0]"), "(index (group xs) 0)");
    assert_eq!(e("xs[0](1)"), "(call (index xs 0) 1)");
}

#[test]
fn test_indexing_binds_tighter_than_unary_and_binary_operators() {
    assert_eq!(e("-xs[0]"), "(neg (index xs 0))");
    assert_eq!(
        e("xs[0] + xs[1] * 2"),
        "(+ (index xs 0) (* (index xs 1) 2))"
    );
    assert_eq!(e("not flags[0]"), "(not (index flags 0))");
}

#[test]
fn test_index_may_be_a_range_or_any_expression() {
    assert_eq!(e("xs[0..2]"), "(index xs (range 0 2))");
}

#[test]
fn test_index_errors() {
    assert!(matches!(
        err_kind("xs[]"),
        ParseErrorKind::MissingExpression { .. }
    ));
    assert!(matches!(
        err_kind("xs[1"),
        ParseErrorKind::MissingClosingDelimiter { expected: "]", .. }
    ));
    assert!(matches!(
        err_kind("xs[1,2]"),
        ParseErrorKind::MissingClosingDelimiter { expected: "]", .. }
    ));
}

#[test]
fn test_index_span_covers_target_and_brackets() {
    let program = parse("xs[1 + 2]").unwrap();
    let span = program.statements[0].span();

    assert_eq!((span.start.offset, span.end.offset), (0, 9));
}

#[test]
fn test_arrays() {
    assert_eq!(e("[]"), "(array)");
    assert_eq!(e("[1, 2, 3]"), "(array 1 2 3)");
    assert_eq!(e("[[1, 2], [3, 4]]"), "(array (array 1 2) (array 3 4))");
    assert_eq!(e("[a + 1, f(b)]"), "(array (+ a 1) (call f b))");
}

#[test]
fn test_trailing_commas_are_rejected() {
    assert!(matches!(
        err_kind("f(1,)"),
        ParseErrorKind::MissingExpression { .. }
    ));
    assert!(matches!(
        err_kind("[1, 2,]"),
        ParseErrorKind::MissingExpression { .. }
    ));
}

// ----------------------------------------------------------
// Errors
// ----------------------------------------------------------

#[test]
fn test_missing_operand() {
    assert!(matches!(
        err_kind("1 +"),
        ParseErrorKind::MissingExpression { .. }
    ));
    assert!(matches!(
        err_kind("* 2"),
        ParseErrorKind::MissingExpression { .. }
    ));
}

#[test]
fn test_missing_closing_delimiters() {
    assert_eq!(
        err_kind("(1 + 2"),
        ParseErrorKind::MissingClosingDelimiter {
            expected: ")",
            found: "end of line".to_string()
        }
    );
    assert!(matches!(
        err_kind("[1, 2"),
        ParseErrorKind::MissingClosingDelimiter { expected: "]", .. }
    ));
    assert!(matches!(
        err_kind("f(1"),
        ParseErrorKind::MissingClosingDelimiter { expected: ")", .. }
    ));
}

#[test]
fn test_invalid_comparison_sequences() {
    for source in [
        "a is b",
        "a is equal b",
        "a is greater b",
        "a is less 3",
        "a is at b",
        "a is not b",
        "a is",
    ] {
        assert!(
            matches!(
                err_kind(source),
                ParseErrorKind::InvalidOperatorSequence { .. }
            ),
            "source: {source:?}"
        );
    }
}

#[test]
fn test_two_expressions_on_one_line_is_an_error() {
    assert!(matches!(
        err_kind("a b"),
        ParseErrorKind::MissingNewline { .. }
    ));
}

#[test]
fn test_lexical_errors_are_reported_as_parse_errors() {
    assert!(matches!(err_kind("\"abc"), ParseErrorKind::Lexical(_)));
}

// ----------------------------------------------------------
// Spans and messages
// ----------------------------------------------------------

#[test]
fn test_binary_span_covers_both_operands() {
    let program = parse("a + b * 2").unwrap();
    let span = program.statements[0].span();

    assert_eq!(span.start.offset, 0);
    assert_eq!(span.end.offset, 9);
}

#[test]
fn test_grouping_span_includes_parentheses() {
    let program = parse("x + (1 + 2)").unwrap();
    let Statement::Expression(s) = &program.statements[0] else {
        panic!()
    };
    let Expression::Binary(b) = &s.expression else {
        panic!()
    };

    assert_eq!(b.right.span().start.offset, 4);
    assert_eq!(b.right.span().end.offset, 11);
}

#[test]
fn test_call_span_covers_callee_and_parenthesis() {
    let program = parse("f(1, 2)").unwrap();
    let span = program.statements[0].span();

    assert_eq!((span.start.offset, span.end.offset), (0, 7));
}

#[test]
fn test_unary_span_starts_at_operator() {
    let program = parse("-x").unwrap();
    let span = program.statements[0].span();

    assert_eq!((span.start.offset, span.end.offset), (0, 2));
}

#[test]
fn test_error_message_has_position() {
    assert_eq!(
        err("let x be 1 +").to_string(),
        "expected an expression, found end of line at line 1, column 13"
    );
}

#[test]
fn test_chained_comparison_error_position() {
    let error = err("a is less than b is less than c");

    assert_eq!(error.span.start.column, 18);
}