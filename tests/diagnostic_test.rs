use melilang::diagnostic::{render, Diagnostic};
use melilang::driver::compile;
use melilang::span::{Position, Span};

fn first_diagnostic(source: &str) -> Diagnostic {
    compile(source)
        .expect_err("expected the source to fail")
        .remove(0)
}

fn pos(line: usize, column: usize) -> Position {
    Position {
        offset: 0,
        line,
        column,
    }
}

fn span(start: (usize, usize), end: (usize, usize)) -> Span {
    Span::new(pos(start.0, start.1), pos(end.0, end.1))
}

// ----------------------------------------------------------
// Rendering
// ----------------------------------------------------------

#[test]
fn test_render_full_layout() {
    let source = "let x: f32 be 1\n";
    let diagnostic = first_diagnostic(source);

    assert_eq!(
        render("main.mlg", source, &diagnostic),
        "\
error: expected f32, found i32 (there is no implicit conversion between i32 and f32)
 --> main.mlg:1:15
  |
1 | let x: f32 be 1
  |               ^
"
    );
}

#[test]
fn test_render_underlines_the_whole_span() {
    let source = "show zzz\n";
    let rendered = render("a.mlg", source, &first_diagnostic(source));

    assert!(
        rendered.ends_with("1 | show zzz\n  |      ^^^\n"),
        "{rendered}"
    );
}

#[test]
fn test_render_gutter_grows_with_the_line_number() {
    let source = "show 1\n".repeat(9) + "show missing\n";
    let rendered = render("a.mlg", &source, &first_diagnostic(&source));

    assert_eq!(
        rendered,
        "\
error: undefined name `missing`
  --> a.mlg:10:6
   |
10 | show missing
   |      ^^^^^^^
"
    );
}

#[test]
fn test_render_keeps_tabs_aligned() {
    let source = "when true:\n\tshow q\n";
    let rendered = render("a.mlg", source, &first_diagnostic(source));

    assert!(
        rendered.ends_with("2 | \tshow q\n  | \t     ^\n"),
        "{rendered:?}"
    );
}

#[test]
fn test_render_counts_characters_not_bytes() {
    let source = "let s be \"日本\" + q\n";
    let diagnostic = first_diagnostic(source);

    assert_eq!(diagnostic.span.start.column, 17);

    let rendered = render("a.mlg", source, &diagnostic);

    assert!(
        rendered.ends_with(&format!("  | {}^\n", " ".repeat(16))),
        "{rendered:?}"
    );
}

#[test]
fn test_render_multiline_span_underlines_the_first_line() {
    let source = "when x:\n  show 1\n";
    let diagnostic = Diagnostic::error("whole block", span((1, 5), (3, 1)));

    assert!(render("a.mlg", source, &diagnostic).ends_with("1 | when x:\n  |     ^^^\n"));
}

#[test]
fn test_render_empty_span_still_shows_a_marker() {
    let source = "let x be\n";
    let diagnostic = Diagnostic::error("here", span((1, 9), (1, 9)));

    assert!(render("a.mlg", source, &diagnostic).ends_with("1 | let x be\n  |         ^\n"));
}

#[test]
fn test_render_line_past_the_end_of_the_source() {
    let source = "show 1\n";
    let diagnostic = Diagnostic::error("end of file", span((2, 1), (2, 1)));
    let rendered = render("a.mlg", source, &diagnostic);

    assert!(rendered.contains("--> a.mlg:2:1"));
    assert!(rendered.ends_with("2 | \n  | ^\n"), "{rendered:?}");
}

#[test]
fn test_render_runtime_error_label() {
    let diagnostic = Diagnostic::runtime_error("division by zero", span((1, 6), (1, 11)));

    assert!(render("a.mlg", "show 1 / 0\n", &diagnostic)
        .starts_with("runtime error: division by zero\n"));
}

// ----------------------------------------------------------
// Conversion from each stage's error
// ----------------------------------------------------------

#[test]
fn test_lexer_error_has_no_position_in_its_message() {
    let diagnostic = first_diagnostic("let x be $\n");

    assert_eq!(diagnostic.label, "error");
    assert_eq!(diagnostic.message, "unexpected character '$'");
    assert_eq!(diagnostic.span.start.column, 10);
}

#[test]
fn test_parser_error_has_no_position_in_its_message() {
    let diagnostic = first_diagnostic("let x be\n");

    assert_eq!(
        diagnostic.message,
        "expected an expression, found end of line"
    );
}

#[test]
fn test_semantic_errors_keep_their_order() {
    let diagnostics = compile("show a\nshow b\nshow c\n").unwrap_err();
    let lines: Vec<usize> = diagnostics.iter().map(|d| d.span.start.line).collect();

    assert_eq!(lines, vec![1, 2, 3]);
}

#[test]
fn test_lexer_and_parser_report_every_error() {
    assert_eq!(compile("let a be $\nlet b be $\n").unwrap_err().len(), 2);
    assert_eq!(compile("let a be\nlet b be\n").unwrap_err().len(), 2);
}

#[test]
fn test_names_and_types_are_not_checked_while_the_syntax_is_broken() {
    let diagnostics = compile("show missing\nlet a be\n").unwrap_err();

    assert_eq!(diagnostics.len(), 1);
    assert!(diagnostics[0].message.contains("expected an expression"));
}

#[test]
fn test_too_many_errors_ends_with_a_note() {
    let diagnostics = compile(&"show )\n".repeat(30)).unwrap_err();
    let last = diagnostics.last().unwrap();

    assert_eq!(diagnostics.len(), 21);
    assert_eq!(last.label, "note");
    assert!(last.message.contains("too many errors"));
}

#[test]
fn test_type_errors_appear_only_when_names_are_valid() {
    let diagnostics = compile("let x: f32 be 1\nshow missing\n").unwrap_err();

    assert_eq!(diagnostics.len(), 1);
    assert!(diagnostics[0].message.contains("undefined name"));
}