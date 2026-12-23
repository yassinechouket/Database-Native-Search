# ADR 007 — PostgreSQL 17 connector for the catalog experiment

**Implemented for local validation · 2026-12-20**

## Decision

Use a dedicated [libpq adapter](../../../crates/postgres/src/pq.rs) for COPY OUT, COPY BOTH and explicit replication feedback. Keep unsafe resource ownership inside this module. Require one fixed product projection and one full-table publication. This limits protocol and schema ambiguity while we test the [bootstrap](005-bootstrap.md) and [recovery](006-recovery.md) decisions.

Import the logical slot's exported snapshot under repeatable read. Stream JSON rows into ten new Tantivy partitions. Start pgoutput protocol v1 at the consistent point. Consume complete transactions through a transactional logical message that marks a publication boundary. This supplies an idle freshness signal without adding a source table. It requires a writable primary and emits WAL.

Store every projected field so an unchanged TOAST value can be recovered from an earlier pending edit or the prior index. Collapse changes by tenant and primary key. Store the generation and end LSN in each changed tenant commit. Under a publication lock, sync and replace the manifest after the tenant commits. Only then send feedback. On restart skip transactions already covered by each tenant's payload. Refuse an ahead source slot or a divergent local checkpoint. A new snapshot is the fallback.

## Consequences

Native libpq is now a build and runtime dependency for searchd. Full stored documents cost space and require filesystem protection. One writer and one local manifest simplify recovery at the cost of blocking fresh reader opens during publication. Readers may expire during rebuilding. The process exits on a broken stream and requires restart. File sync and rename have passed [process-level drills](../../benchmarks/results/milestone-3.md). Power-loss durability remains unverified, especially directory metadata on Windows.

Review this decision before supporting additional schemas, multiple hosts or untrusted clients. See PostgreSQL 17 [replication protocol](https://www.postgresql.org/docs/17/protocol-replication.html) and [logical message formats](https://www.postgresql.org/docs/17/protocol-logicalrep-message-formats.html).
