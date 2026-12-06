mod common;

use common::{err, err_kind, tree};
use melilang::ast::*;
use melilang::parser::{parse, ParseErrorKind};

// ----------------------------------------------------------
// Declarations and assignment
// ----------------------------------------------------------

#[test]
fn test_let_and_var() {
    assert_eq!(tree("let x be 1\n"), "(let x 1)");
    assert_eq!(tree("var x be 1\n"), "(var x 1)");
}

#[test]
fn test_let_with_type_annotation() {
    assert_eq!(tree("let x: i32 be 100\n"), "(let x: i32 100)");
    assert_eq!(tree("var lr: f32 be 0.01\n"), "(var lr: f32 0.01)");
}

#[test]
fn test_generic_type_annotations() {
    assert_eq!(
        tree("let img: Array[f32, 224, 224] be x\n"),
        "(let img: Array[f32, 224, 224] x)"
    );
    assert_eq!(
        tree("let r: Result[Tensor[f32, 3], Error] be x\n"),
        "(let r: Result[Tensor[f32, 3], Error] x)"
    );
    assert_eq!(tree("let o: Option[i32] be x\n"), "(let o: Option[i32] x)");
}

#[test]
fn test_constant_declaration() {
    assert_eq!(tree("define MAX_SIZE as 100\n"), "(define MAX_SIZE 100)");
}

#[test]
fn test_assignment() {
    assert_eq!(tree("set x to x + 1\n"), "(set x (+ x 1))");
}

#[test]
fn test_declaration_with_complex_value() {
    assert_eq!(
        tree("let y be f(a, 2) * [1, 2]\n"),
        "(let y (* (call f a 2) (array 1 2)))"
    );
}

#[test]
fn test_indexing_in_a_declaration() {
    assert_eq!(tree("let y be xs[0]\n"), "(let y (index xs 0))");
}

#[test]
fn test_simple_statements_without_final_newline() {
    assert_eq!(tree("show x"), "(show x)");
    assert_eq!(tree("let a be 1"), "(let a 1)");
}

#[test]
fn test_assignment_to_an_element() {
    assert_eq!(tree("set xs[1] to 5\n"), "(set xs[1] 5)");
    assert_eq!(tree("set m[0][1] to 2.0\n"), "(set m[0][1] 2.0)");
    assert_eq!(
        tree("set xs[i + 1] to xs[i] * 2\n"),
        "(set xs[(+ i 1)] (* (index xs i) 2))"
    );
}

#[test]
fn test_assignment_to_an_element_errors() {
    assert!(matches!(
        err_kind("set xs[1 to 5\n"),
        ParseErrorKind::MissingClosingDelimiter { expected: "]", .. }
    ));
    assert!(matches!(
        err_kind("set xs[] to 5\n"),
        ParseErrorKind::MissingExpression { .. }
    ));
    assert!(matches!(
        err_kind("set xs[0]\n"),
        ParseErrorKind::UnexpectedToken { .. }
    ));
    // Only a name can be indexed on the left of `set`.
    assert!(matches!(
        err_kind("set f(1)[0] to 5\n"),
        ParseErrorKind::UnexpectedToken { .. }
    ));
}

#[test]
fn test_assignment_indices_are_kept_in_the_tree() {
    let program = parse("set m[0][1] to 2\n").unwrap();
    let Statement::Assignment(a) = &program.statements[0] else {
        panic!()
    };

    assert_eq!(a.target.name, "m");
    assert_eq!(a.indices.len(), 2);
}

#[test]
fn test_show_use_return() {
    assert_eq!(tree("show \"hi\"\n"), "(show \"hi\")");
    assert_eq!(tree("use ml\n"), "(use ml)");
    assert_eq!(tree("use ml.layers.dense\n"), "(use ml.layers.dense)");
    assert_eq!(tree("return x\n"), "(return x)");
    assert_eq!(tree("return\n"), "(return)");
}

#[test]
fn test_expression_statement() {
    assert_eq!(
        tree("train(model, data)\n"),
        "(expr (call train model data))"
    );
}

#[test]
fn test_several_statements_and_blank_lines() {
    assert_eq!(
        tree("let a be 1\n\n# comment\nlet b be 2\nshow a + b\n"),
        "(let a 1) (let b 2) (show (+ a b))"
    );
}

#[test]
fn test_empty_program() {
    assert!(parse("").unwrap().statements.is_empty());
    assert!(parse("\n\n# only a comment\n")
        .unwrap()
        .statements
        .is_empty());
}

// ----------------------------------------------------------
// Functions
// ----------------------------------------------------------

#[test]
fn test_function_definition() {
    let source = "define function add(a: i32, b: i32) returns i32:\n    return a + b\n";

    assert_eq!(
        tree(source),
        "(function add (a: i32 b: i32) -> i32 (block (return (+ a b))))"
    );
}

#[test]
fn test_function_without_parameters_or_return_type() {
    assert_eq!(
        tree("define function hello():\n    show \"hi\"\n"),
        "(function hello () (block (show \"hi\")))"
    );
}

#[test]
fn test_function_with_generic_types() {
    assert_eq!(
        tree("define function f(x: Tensor[f32, 3]) returns Option[f32]:\n    return x\n"),
        "(function f (x: Tensor[f32, 3]) -> Option[f32] (block (return x)))"
    );
}

#[test]
fn test_function_followed_by_more_code() {
    assert_eq!(
        tree("define function f():\n    return 1\nshow f()\n"),
        "(function f () (block (return 1))) (show (call f))"
    );
}

#[test]
fn test_function_errors() {
    assert!(matches!(
        err_kind("define function f:\n    return 1\n"),
        ParseErrorKind::InvalidFunctionDeclaration { .. }
    ));
    assert!(matches!(
        err_kind("define function f(a):\n    return 1\n"),
        ParseErrorKind::InvalidFunctionDeclaration { .. }
    ));
    assert!(matches!(
        err_kind("define function f(a: i32,):\n    return 1\n"),
        ParseErrorKind::UnexpectedToken { .. }
    ));
    assert!(matches!(
        err_kind("define function f(a: i32:\n    return 1\n"),
        ParseErrorKind::MissingClosingDelimiter { expected: ")", .. }
    ));
    assert!(matches!(
        err_kind("define function (a: i32):\n    return 1\n"),
        ParseErrorKind::UnexpectedToken { .. }
    ));
    assert!(matches!(
        err_kind("define function f() returns:\n    return 1\n"),
        ParseErrorKind::InvalidTypeAnnotation { .. }
    ));
}

// ----------------------------------------------------------
// Conditionals
// ----------------------------------------------------------

#[test]
fn test_when() {
    assert_eq!(
        tree("when x is greater than 1:\n    show x\n"),
        "(if (when (gt x 1) (block (show x))))"
    );
}

#[test]
fn test_when_otherwise() {
    assert_eq!(
        tree("when a:\n    show 1\notherwise:\n    show 2\n"),
        "(if (when a (block (show 1))) (otherwise (block (show 2))))"
    );
}

#[test]
fn test_otherwise_when_chain() {
    assert_eq!(
        tree("when a:\n    show 1\notherwise when b:\n    show 2\notherwise when c:\n    show 3\notherwise:\n    show 4\n"),
        "(if (when a (block (show 1))) (when b (block (show 2))) (when c (block (show 3))) (otherwise (block (show 4))))"
    );
}

#[test]
fn test_nested_conditional() {
    assert_eq!(
        tree("when a:\n    when b:\n        show 1\n    otherwise:\n        show 2\nshow 3\n"),
        "(if (when a (block (if (when b (block (show 1))) (otherwise (block (show 2))))))) (show 3)"
    );
}

#[test]
fn test_otherwise_without_when() {
    assert!(matches!(
        err_kind("otherwise:\n    show 1\n"),
        ParseErrorKind::InvalidConditionalStructure { .. }
    ));
}

#[test]
fn test_otherwise_not_last() {
    assert!(matches!(
        err_kind("when a:\n    show 1\notherwise:\n    show 2\notherwise when b:\n    show 3\n"),
        ParseErrorKind::InvalidConditionalStructure { .. }
    ));
}

#[test]
fn test_duplicate_otherwise() {
    assert!(matches!(
        err_kind("when a:\n    show 1\notherwise:\n    show 2\notherwise:\n    show 3\n"),
        ParseErrorKind::InvalidConditionalStructure { .. }
    ));
}

#[test]
fn test_otherwise_after_a_separate_statement_is_orphan() {
    assert!(matches!(
        err_kind("when a:\n    show 1\nshow 2\notherwise:\n    show 3\n"),
        ParseErrorKind::InvalidConditionalStructure { .. }
    ));
}

// ----------------------------------------------------------
// Loops
// ----------------------------------------------------------

#[test]
fn test_for_each() {
    assert_eq!(
        tree("repeat for each i in 0..10:\n    show i\n"),
        "(for i (range 0 10) (block (show i)))"
    );
    assert_eq!(
        tree("repeat for each x in items:\n    show x\n"),
        "(for x items (block (show x)))"
    );
}

#[test]
fn test_while() {
    assert_eq!(
        tree("repeat while n is greater than 0:\n    set n to n - 1\n"),
        "(while (gt n 0) (block (set n (- n 1))))"
    );
}

#[test]
fn test_repeat_errors() {
    assert!(matches!(
        err_kind("repeat:\n    show 1\n"),
        ParseErrorKind::UnexpectedToken { .. }
    ));
    assert!(matches!(
        err_kind("repeat for i in x:\n    show 1\n"),
        ParseErrorKind::UnexpectedToken { .. }
    ));
    assert!(matches!(
        err_kind("repeat for each i of x:\n    show 1\n"),
        ParseErrorKind::UnexpectedToken { .. }
    ));
}

// ----------------------------------------------------------
// Blocks and indentation
// ----------------------------------------------------------

#[test]
fn test_block_with_several_statements() {
    assert_eq!(
        tree("repeat while a:\n    let b be 1\n    show b\n    set a to false\n"),
        "(while a (block (let b 1) (show b) (set a false)))"
    );
}

#[test]
fn test_deeply_nested_blocks_close_together() {
    assert_eq!(
        tree("when a:\n    when b:\n        when c:\n            show 1\nshow 2\n"),
        "(if (when a (block (if (when b (block (if (when c (block (show 1)))))))))) (show 2)"
    );
}

#[test]
fn test_missing_colon() {
    assert!(matches!(
        err_kind("when x\n    show 1\n"),
        ParseErrorKind::MissingColon { .. }
    ));
    assert!(matches!(
        err_kind("repeat while x\n    show 1\n"),
        ParseErrorKind::MissingColon { .. }
    ));
}

#[test]
fn test_missing_block() {
    // Nothing indented after the colon.
    assert!(matches!(
        err_kind("when x:\nshow 1\n"),
        ParseErrorKind::MissingBlock { .. }
    ));
    // Block on the same line is not supported.
    assert!(matches!(
        err_kind("when x: show 1\n"),
        ParseErrorKind::MissingBlock { .. }
    ));
    // End of file right after the colon.
    assert!(matches!(
        err_kind("when x:"),
        ParseErrorKind::MissingBlock { .. }
    ));
}

#[test]
fn test_unexpected_indent() {
    assert_eq!(
        err_kind("let a be 1\n    let b be 2\n"),
        ParseErrorKind::UnexpectedIndent
    );
    assert_eq!(err_kind("    show 1\n"), ParseErrorKind::UnexpectedIndent);
}

#[test]
fn test_unexpected_indent_inside_block() {
    assert_eq!(
        err_kind("when a:\n    show 1\n        show 2\n"),
        ParseErrorKind::UnexpectedIndent
    );
}

#[test]
fn test_lexical_indentation_errors_pass_through() {
    assert!(matches!(
        err_kind("when a:\n        show 1\n    show 2\n"),
        ParseErrorKind::Lexical(_)
    ));
}

// ----------------------------------------------------------
// Other statement errors
// ----------------------------------------------------------

#[test]
fn test_missing_be() {
    assert!(matches!(
        err_kind("let x 1\n"),
        ParseErrorKind::UnexpectedToken { .. }
    ));
    assert!(matches!(
        err_kind("let x = 1\n"),
        ParseErrorKind::UnexpectedToken { .. }
    ));
}

#[test]
fn test_missing_to_in_set() {
    assert!(matches!(
        err_kind("set x 1\n"),
        ParseErrorKind::UnexpectedToken { .. }
    ));
}

#[test]
fn test_missing_as_in_define() {
    assert!(matches!(
        err_kind("define X 1\n"),
        ParseErrorKind::UnexpectedToken { .. }
    ));
}

#[test]
fn test_invalid_type_annotation() {
    assert!(matches!(
        err_kind("let x: 5 be 1\n"),
        ParseErrorKind::InvalidTypeAnnotation { .. }
    ));
    assert!(matches!(
        err_kind("let x: be 1\n"),
        ParseErrorKind::InvalidTypeAnnotation { .. }
    ));
    assert!(matches!(
        err_kind("let x: Array[] be 1\n"),
        ParseErrorKind::InvalidTypeAnnotation { .. }
    ));
    assert!(matches!(
        err_kind("let x: Array[f32 be 1\n"),
        ParseErrorKind::MissingClosingDelimiter { expected: "]", .. }
    ));
}

#[test]
fn test_missing_value() {
    assert!(matches!(
        err_kind("let x be\n"),
        ParseErrorKind::MissingExpression { .. }
    ));
    assert!(matches!(
        err_kind("show\n"),
        ParseErrorKind::MissingExpression { .. }
    ));
}

#[test]
fn test_extra_tokens_after_statement() {
    assert!(matches!(
        err_kind("let x be 1 2\n"),
        ParseErrorKind::MissingNewline { .. }
    ));
}

#[test]
fn test_use_requires_names() {
    assert!(matches!(
        err_kind("use ml.\n"),
        ParseErrorKind::UnexpectedToken { .. }
    ));
    assert!(matches!(
        err_kind("use 5\n"),
        ParseErrorKind::UnexpectedToken { .. }
    ));
}

// ----------------------------------------------------------
// Spans and messages
// ----------------------------------------------------------

#[test]
fn test_statement_span_excludes_newline() {
    let program = parse("let x be 1\nshow x\n").unwrap();
    let first = program.statements[0].span();
    let second = program.statements[1].span();

    assert_eq!((first.start.offset, first.end.offset), (0, 10));
    assert_eq!(second.start.line, 2);
    assert_eq!((second.start.offset, second.end.offset), (11, 17));
}

#[test]
fn test_block_statement_span_covers_whole_block() {
    let source = "when a:\n    show 1\n    show 2\nshow 3\n";
    let program = parse(source).unwrap();
    let span = program.statements[0].span();

    assert_eq!(span.start.offset, 0);
    assert_eq!(
        &source[..span.end.offset],
        "when a:\n    show 1\n    show 2"
    );
}

#[test]
fn test_block_span_starts_at_first_statement() {
    let program = parse("when a:\n    show 1\n").unwrap();
    let Statement::Conditional(c) = &program.statements[0] else {
        panic!()
    };
    let block = &c.branches[0].body;

    assert_eq!(block.span.start.line, 2);
    assert_eq!(block.span.start.column, 5);
}

#[test]
fn test_program_span() {
    let program = parse("let x be 1\nshow x\n").unwrap();

    assert_eq!(program.span.start.offset, 0);
    assert_eq!(program.span.end.offset, 17);
}

#[test]
fn test_variable_declaration_fields() {
    let program = parse("var count: i32 be 0\n").unwrap();
    let Statement::VariableDeclaration(v) = &program.statements[0] else {
        panic!()
    };

    assert!(v.mutable);
    assert_eq!(v.name.name, "count");
    assert_eq!(v.name.span.start.column, 5);
    assert!(v.type_annotation.is_some());
}

#[test]
fn test_error_messages() {
    assert_eq!(
        err("let x 1\n").to_string(),
        "expected `be`, found an integer literal at line 1, column 7"
    );
    assert_eq!(
        err("when x\n    show 1\n").to_string(),
        "expected `:`, found end of line at line 1, column 7"
    );
    assert_eq!(
        err("otherwise:\n    show 1\n").to_string(),
        "`otherwise` without a preceding `when` at line 1, column 1"
    );
}

#[test]
fn test_lexical_error_message_is_not_duplicated() {
    assert_eq!(
        err("let s be \"abc\n").to_string(),
        "unterminated string literal at line 1, column 10"
    );
}