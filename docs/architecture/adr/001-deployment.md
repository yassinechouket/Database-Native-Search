# ADR 001 — Run one external Rust process

**Proposed · 2026-12-20 · awaiting review**

## Context

Managed deployments vary in extension support. Catalog search can tolerate explicitly measured delay.

## Decision

Deploy locally with Docker and a persistent Linux volume in the customer network. Keep configuration local and expose private HTTP later.

## Alternatives

A native extension retains SQL visibility and joins. A cluster adds redundancy and coordination. Neither is needed to test offloading.

## Consequences and review trigger

Duplicate data, source WAL and single-host downtime. Prefer native search if immediate transactional reads dominate. Revisit distribution only after capacity or availability evidence.

[Design and evidence](../system-overview.md) · [Validation plan](../../benchmarks/benchmark-methodology.md)
