//! Product model, search filters and the bounded query language.
//!
//! Untrusted input enters here. Deserializing rejects unknown fields and
//! [`Request::parse`] enforces every limit, so later layers only see valid
//! searches.
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

mod query;

use anyhow::{Result, ensure};
use serde::Deserialize;

pub use query::Expr;

const MAX_LIMIT: usize = 100;
const MAX_CATEGORIES: usize = 100;

/// One catalog row, as stored in the source table.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Product {
    /// Unique within a tenant only. Two tenants may use the same ID.
    pub id: u64,
    pub tenant_id: u64,
    pub name: String,
    pub brand: String,
    pub category: String,
    pub description: String,
    pub sku: String,
    pub price_cents: u64,
    pub available: bool,
    /// Listing date, kept as text because search does not use it.
    pub listed: String,
}

/// A search as the client sends it. Call [`Request::parse`] before using it.
///
/// It has no tenant field: the caller's identity decides the tenant, never the
/// request.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub query: String,
    #[serde(default)]
    pub filters: Filters,
    #[serde(default = "default_limit")]
    pub limit: usize,
}

/// Conditions a product must meet, all of them, without affecting its score.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filters {
    pub available: Option<bool>,
    /// Matches a product in any of these categories. Case-sensitive.
    pub category: Option<Vec<String>>,
    pub price_cents: Option<PriceRange>,
}

/// Prices from `gte` up to, but not including, `lt`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PriceRange {
    pub gte: u64,
    pub lt: u64,
}

fn default_limit() -> usize {
    20
}

impl Request {
    /// Checks every limit and returns the parsed query.
    ///
    /// # Errors
    ///
    /// Fails when the result limit, a filter or the query is invalid. Messages
    /// never contain the user's text, so they are safe to log.
    pub fn parse(&self) -> Result<Expr> {
        ensure!(
            (1..=MAX_LIMIT).contains(&self.limit),
            "limit must be 1 to {MAX_LIMIT}"
        );
        if let Some(categories) = &self.filters.category {
            ensure!(
                (1..=MAX_CATEGORIES).contains(&categories.len()),
                "category filter must have 1 to {MAX_CATEGORIES} values"
            );
        }
        if let Some(price) = &self.filters.price_cents {
            ensure!(price.gte < price.lt, "price range is empty");
        }
        query::parse(&self.query)
    }
}
