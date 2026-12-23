//! The query language.
//!
//! ```text
//! query   = sku | any_of
//! any_of  = all_of ("OR" all_of)*
//! all_of  = operand (("AND" "NOT"? )? operand)*
//! operand = word | "(" any_of ")"
//! ```

use std::iter::Peekable;
use std::str::SplitWhitespace;

use anyhow::{Context, Result, bail, ensure};

const MAX_QUERY_BYTES: usize = 512;
const MAX_WORDS: usize = 32;
const MAX_DEPTH: usize = 4;
/// Tantivy's default analyzer drops words this long, so they could never match.
const WORD_BYTES_LIMIT: usize = 40;

/// What a product must contain to match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    /// One lowercase word, found in any text field.
    Word(String),
    /// A complete SKU in uppercase, matched exactly.
    Sku(String),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    /// Matches the first expression but not the second.
    Except(Box<Expr>, Box<Expr>),
}

pub(crate) fn parse(query: &str) -> Result<Expr> {
    ensure!(
        query.len() <= MAX_QUERY_BYTES,
        "query is longer than {MAX_QUERY_BYTES} bytes"
    );
    let query = query.trim();
    ensure!(!query.is_empty(), "query is empty");
    if query.contains('-') {
        return sku(query);
    }

    let spaced = query.replace('(', " ( ").replace(')', " ) ");
    let mut parser = Parser {
        tokens: spaced.split_whitespace().peekable(),
        words: 0,
    };
    let expr = parser.any_of(0)?;
    ensure!(
        parser.tokens.next().is_none(),
        "closing parenthesis has no opening one"
    );
    Ok(expr)
}

fn sku(text: &str) -> Result<Expr> {
    let valid = text
        .split('-')
        .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric()));
    ensure!(
        valid,
        "a term with a hyphen must be one complete SKU and the whole query"
    );
    Ok(Expr::Sku(text.to_ascii_uppercase()))
}

struct Parser<'query> {
    tokens: Peekable<SplitWhitespace<'query>>,
    words: usize,
}

impl Parser<'_> {
    fn any_of(&mut self, depth: usize) -> Result<Expr> {
        let mut left = self.all_of(depth)?;
        while self.tokens.next_if_eq(&"OR").is_some() {
            left = Expr::Or(Box::new(left), Box::new(self.all_of(depth)?));
        }
        Ok(left)
    }

    fn all_of(&mut self, depth: usize) -> Result<Expr> {
        let mut left = self.operand(depth)?;
        while !matches!(self.tokens.peek(), None | Some(&("OR" | ")"))) {
            let has_and = self.tokens.next_if_eq(&"AND").is_some();
            let excludes = has_and && self.tokens.next_if_eq(&"NOT").is_some();
            let right = Box::new(self.operand(depth)?);
            left = if excludes {
                Expr::Except(Box::new(left), right)
            } else {
                Expr::And(Box::new(left), right)
            };
        }
        Ok(left)
    }

    fn operand(&mut self, depth: usize) -> Result<Expr> {
        match self.tokens.next().context("missing search term")? {
            "(" => {
                ensure!(
                    depth < MAX_DEPTH,
                    "groups nest deeper than {MAX_DEPTH} levels"
                );
                let group = self.any_of(depth + 1)?;
                ensure!(
                    self.tokens.next() == Some(")"),
                    "opening parenthesis has no closing one"
                );
                Ok(group)
            }
            ")" => bail!("missing search term"),
            "AND" | "OR" | "NOT" => bail!("misplaced operator"),
            word => self.word(word),
        }
    }

    fn word(&mut self, text: &str) -> Result<Expr> {
        ensure!(
            text.chars().all(char::is_alphanumeric),
            "search terms may contain only letters and digits"
        );
        ensure!(
            text.len() < WORD_BYTES_LIMIT,
            "search terms must be shorter than {WORD_BYTES_LIMIT} bytes"
        );
        self.words += 1;
        ensure!(
            self.words <= MAX_WORDS,
            "query has more than {MAX_WORDS} words"
        );
        Ok(Expr::Word(text.to_lowercase()))
    }
}
