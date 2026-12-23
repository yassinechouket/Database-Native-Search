# ADR 003 — Route immutable logical keys to tenant indexes

**Proposed · 2026-12-20 · awaiting review**

## Context

Physical addresses change and tenant filters alone leave shared dictionary statistics.

## Decision

Use a typed source/table/tenant/product key and ten tenant-local indexes. Enforce scoped capabilities and tenant equality. Use client certificates with current server grants for the private API.

## Alternatives

A global filtered index simplifies checkpointing but shares statistics. Per-process tenants improve fault isolation at higher deployment cost. Bearer credentials require their own revocation strategy.

## Consequences and review trigger

Measure open files, memory, write amplification and skew. Require immutable ownership. Revisit partitioning before expanding tenant count.

[Design and evidence](../system-overview.md) · [Validation plan](../../benchmarks/benchmark-methodology.md)
