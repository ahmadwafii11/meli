use melilang::lexer::{tokenize, LexerErrorKind, TokenKind};

#[test]
fn test_tokenize_always_ends_with_eof() {
    for source in ["", "x", "x\n", "when a:\n    x\n", "# comment\n"] {
        let tokens = tokenize(source).unwrap();

        assert_eq!(
            tokens.last().map(|t| t.kind),
            Some(TokenKind::Eof),
            "source: {source:?}"
        );
        assert_eq!(
            tokens.iter().filter(|t| t.kind == TokenKind::Eof).count(),
            1,
            "source: {source:?}"
        );
    }
}

#[test]
fn test_tokenize_empty_source_is_only_eof() {
    let tokens = tokenize("").unwrap();

    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens[0].kind, TokenKind::Eof);
}

#[test]
fn test_tokenize_block_structure() {
    let kinds: Vec<TokenKind> = tokenize("when a:\n    x\ny\n")
        .unwrap()
        .into_iter()
        .map(|t| t.kind)
        .collect();

    assert_eq!(
        kinds,
        vec![
            TokenKind::When,
            TokenKind::Identifier,
            TokenKind::Colon,
            TokenKind::Newline,
            TokenKind::Indent,
            TokenKind::Identifier,
            TokenKind::Newline,
            TokenKind::Dedent,
            TokenKind::Identifier,
            TokenKind::Newline,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn test_tokenize_stops_at_first_error() {
    let error = tokenize("let a be \"abc\nlet b be 'xy'\n").unwrap_err();

    assert_eq!(error.kind, LexerErrorKind::UnterminatedString);
    assert_eq!(error.span.start.line, 1);
}

#[test]
fn test_tokenize_reports_error_after_valid_tokens() {
    let error = tokenize("let x be 1\nlet y be $\n").unwrap_err();

    assert!(matches!(
        error.kind,
        LexerErrorKind::UnexpectedCharacter { .. }
    ));
    assert_eq!(error.span.start.line, 2);
}