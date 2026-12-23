# ADR 005 — Pair a slot snapshot with pgoutput

**Proposed · 2026-12-20 · awaiting review**

## Context

Changes during a long copy must survive without a gap.

## Decision

On PG17 import the exported logical slot snapshot, copy into a hidden generation and consume from its consistent point. Use v1 committed transactions and explicit progress.

## Alternatives

Timestamp polling misses deletes and transaction ordering. A transactional outbox requires application changes. A durable spool adds another recovery system.

## Consequences and review trigger

WAL and snapshot retention constrain copy time. Reject insufficient headroom. Revisit spooling for long copies or bursts.

[Design and evidence](../system-overview.md) · [Validation plan](../../benchmarks/benchmark-methodology.md)
