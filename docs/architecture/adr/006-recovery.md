# ADR 006 — Persist partition progress before feedback

**Proposed · 2026-12-20 · awaiting review**

## Context

Separate index commits can fail between tenants. PostgreSQL can resend transactions or start ahead of an old backup.

## Decision

Record each tenant end position in its index commit, then sync a global manifest, switch readers and acknowledge. Replay by local progress under a single fenced writer.

## Alternatives

An independent offset written first can lose changes. A coordinated local log can cover slower storage but needs durable replay and compaction.

## Consequences and review trigger

Recovery can require downtime or a new snapshot. Fault-test media durability and ahead-of-manifest partitions. Block deployment if replay cannot reconstruct exact projected rows.

[Design and evidence](../system-overview.md) · [Validation plan](../../benchmarks/benchmark-methodology.md)
