# ADR 004 — Use bounded Boolean queries and field BM25

**Proposed · 2026-12-20 · awaiting review**

## Context

Search must combine phrases later with exact SKUs and mandatory filters now.

## Decision

Compile a restricted typed tree, score field terms independently, filter before top K and expose no exact totals by default.

## Alternatives

BM25F requires combined field statistics. Raw parser passthrough expands the permission surface. Post-filtering can underfill results.

## Consequences and review trigger

Scores depend on corpus and merges. Ties can change. Reconsider ranking after held-out judgments and validate optimization against exhaustive results.

[Design and evidence](../system-overview.md) · [Validation plan](../../benchmarks/benchmark-methodology.md)
