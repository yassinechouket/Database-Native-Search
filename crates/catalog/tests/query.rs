use catalog::{Expr, Filters, Request};

fn parse(query: &str) -> Result<Expr, String> {
    let request = Request {
        query: query.into(),
        filters: Filters::default(),
        limit: 20,
    };
    request.parse().map_err(|error| error.to_string())
}

#[track_caller]
fn assert_rejected(query: &str, reason: &str) {
    let error = parse(query).unwrap_err();
    assert!(
        error.contains(reason),
        "{query:?}: got {error:?}, want {reason:?}"
    );
}

fn word(text: &str) -> Expr {
    Expr::Word(text.into())
}
fn and(left: Expr, right: Expr) -> Expr {
    Expr::And(Box::new(left), Box::new(right))
}
fn or(left: Expr, right: Expr) -> Expr {
    Expr::Or(Box::new(left), Box::new(right))
}
fn except(left: Expr, right: Expr) -> Expr {
    Expr::Except(Box::new(left), Box::new(right))
}

#[test]
fn adjacent_words_mean_and() {
    let expected = Ok(and(word("industrial"), word("pump")));

    assert_eq!(parse("industrial pump"), expected);
    assert_eq!(parse("industrial AND pump"), expected);
}

#[test]
fn words_are_lowercased() {
    assert_eq!(parse("  PumP "), Ok(word("pump")));
    assert_eq!(parse("ÉCROU"), Ok(word("écrou")));
}

#[test]
fn only_uppercase_operators_are_operators() {
    assert_eq!(
        parse("a or b"),
        Ok(and(and(word("a"), word("or")), word("b")))
    );
}

#[test]
fn and_binds_tighter_than_or() {
    assert_eq!(
        parse("a OR b AND c"),
        Ok(or(word("a"), and(word("b"), word("c"))))
    );
    assert_eq!(
        parse("a b OR c"),
        Ok(or(and(word("a"), word("b")), word("c")))
    );
    assert_eq!(
        parse("a AND NOT b OR c"),
        Ok(or(except(word("a"), word("b")), word("c")))
    );
}

#[test]
fn operators_group_from_the_left() {
    assert_eq!(
        parse("a AND NOT b c"),
        Ok(and(except(word("a"), word("b")), word("c")))
    );
    assert_eq!(
        parse("a OR b OR c"),
        Ok(or(or(word("a"), word("b")), word("c")))
    );
}

#[test]
fn parentheses_override_precedence() {
    assert_eq!(
        parse("(industrial OR hydraulic) AND NOT valve"),
        Ok(except(
            or(word("industrial"), word("hydraulic")),
            word("valve")
        ))
    );
    assert_eq!(
        parse("a AND NOT(b OR c)"),
        Ok(except(word("a"), or(word("b"), word("c"))))
    );
}

#[test]
fn a_hyphenated_query_is_an_exact_sku() {
    assert_eq!(parse("PUMP-SS-002"), Ok(Expr::Sku("PUMP-SS-002".into())));
    assert_eq!(parse(" pump-ss-002 "), Ok(Expr::Sku("PUMP-SS-002".into())));
}

#[test]
fn rejects_a_malformed_or_mixed_sku() {
    for query in [
        "-",
        "-PUMP",
        "PUMP-",
        "PUMP--002",
        "PUMP-É",
        "pump PUMP-SS-002",
        "(A-1)",
    ] {
        assert_rejected(query, "SKU");
    }
}

#[test]
fn rejects_an_empty_query() {
    for query in ["", " \t\n"] {
        assert_rejected(query, "empty");
    }
}

#[test]
fn rejects_missing_terms() {
    for query in ["()", "a AND", "a OR", "a AND NOT", "(a OR )", "(", ")"] {
        assert_rejected(query, "missing search term");
    }
}

#[test]
fn rejects_misplaced_operators() {
    for query in [
        "AND a",
        "OR a",
        "NOT a",
        "a NOT b",
        "a OR NOT b",
        "a AND OR b",
        "a AND NOT NOT b",
    ] {
        assert_rejected(query, "misplaced operator");
    }
}

#[test]
fn rejects_unbalanced_parentheses() {
    for query in ["(a", "(a OR b", "((a)", "a)", "(a))"] {
        assert_rejected(query, "parenthesis");
    }
}

#[test]
fn rejects_punctuation_instead_of_dropping_it() {
    for query in ["\"steel pump\"", "pump,", "name:pump", "pum*", "🦀"] {
        assert_rejected(query, "letters and digits");
    }
}

#[test]
fn query_is_at_most_512_bytes() {
    assert!(parse(&format!("a{}", " ".repeat(511))).is_ok());
    assert_rejected(&format!("a{}", " ".repeat(512)), "512 bytes");
}

#[test]
fn query_has_at_most_32_words() {
    assert!(parse(&["a"; 32].join(" ")).is_ok());
    assert_rejected(&["a"; 33].join(" "), "32 words");
    assert_rejected(&["a"; 33].join(" OR "), "32 words");
}

#[test]
fn words_are_shorter_than_40_bytes() {
    assert!(parse(&"a".repeat(39)).is_ok());
    assert_rejected(&"a".repeat(40), "40 bytes");
    assert_rejected(&"é".repeat(20), "40 bytes");
}

#[test]
fn groups_nest_at_most_4_deep() {
    let nested = |depth| format!("{}a{}", "(".repeat(depth), ")".repeat(depth));

    assert_eq!(parse(&nested(4)), Ok(word("a")));
    assert_rejected(&nested(5), "nest");
    assert_rejected(&"(".repeat(512), "nest");
    assert!(
        parse(&["(a)"; 32].join(" ")).is_ok(),
        "siblings are not nesting"
    );
}

#[test]
fn errors_never_repeat_the_query() {
    for query in ["secret!", "secret-", "(secret", "secret)", "secret NOT x"] {
        assert!(!parse(query).unwrap_err().contains("secret"), "{query:?}");
    }
}

/// Writes every group out in full, so the text has only one possible reading.
fn explicit(expr: &Expr) -> String {
    match expr {
        Expr::Word(text) | Expr::Sku(text) => text.clone(),
        Expr::And(a, b) => format!("({} AND {})", explicit(a), explicit(b)),
        Expr::Or(a, b) => format!("({} OR {})", explicit(a), explicit(b)),
        Expr::Except(a, b) => format!("({} AND NOT {})", explicit(a), explicit(b)),
    }
}

fn search_words(query: &str) -> String {
    query.chars().filter(char::is_ascii_lowercase).collect()
}

/// Tries every sequence of up to five tokens: none may panic, and each accepted
/// query must keep its words and mean the same thing once its grouping is
/// written out.
#[test]
fn every_short_query_is_rejected_or_unambiguous() {
    let tokens = ["a", "b", "AND", "OR", "NOT", "(", ")"];
    let mut queries = vec![String::new()];
    let mut accepted = 0;
    for _ in 0..5 {
        queries = queries
            .iter()
            .flat_map(|start| tokens.map(|token| format!("{start} {token}")))
            .collect();
        for query in &queries {
            if let Ok(expr) = parse(query) {
                accepted += 1;
                let text = explicit(&expr);
                assert_eq!(search_words(&text), search_words(query), "{query}");
                assert_eq!(parse(&text), Ok(expr), "{query}");
            }
        }
    }
    assert!(accepted > 100, "only {accepted} queries were accepted");
}
