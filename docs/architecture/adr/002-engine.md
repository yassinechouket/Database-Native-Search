# ADR 002 — Embed upstream Tantivy

**Proposed · 2026-12-20 · awaiting review**

## Context

The first question is whether filtered catalog ranking is competitive under updates.

## Decision

Pin upstream 0.27.0 for the trial. Reuse its dictionary, postings, fast fields, scorer, directory and merges.

## Alternatives

A custom bitmap core gives format control but requires a new persistence and scoring stack. ParadeDB embeds PostgreSQL assumptions. OpenSearch adds a service.

## Consequences and review trigger

Profile actual scorer dispatch and merge tails. Try schema and collector adjustments before a new codec. Require exhaustive parity and end-to-end gains for replacements.

[Design and evidence](../system-overview.md) · [Validation plan](../../benchmarks/benchmark-methodology.md)
