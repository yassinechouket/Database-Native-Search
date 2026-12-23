# PostgreSQL bootstrap, replay and recovery

Proposed for PostgreSQL 17, one primary, one unpartitioned products table and ten fixed tenants. The protocol facts below are documented. Durability under faults is an experiment, not an established property.

## Admission

Use a private, certificate-verified direct connection to the primary. Check system identifier, database OID, primary lineage, relation OID, key and column metadata, publication membership and actions, logical WAL, available senders, slots and disk headroom. Record a unique generation and slot name, a source epoch and mapping hash. Fence to one owner of the data volume and slot. Refuse arbitrary slot adoption. Freeze DDL and publication changes during operation with an operator-controlled migration procedure. Periodic catalog checks detect drift but cannot prove a change was never made.

Require a non-null primary key (tenant_id, id) under DEFAULT replica identity for routing deletes without a heap lookup. Require immutable tenant ownership, publish all four DML actions, use the same column projection and full row population in both paths. The implemented connector uses a transactional logical message to track idle progress as described in [ADR 007](adr/007-postgres-prototype.md). No joins, row-filtered publications, generated fields, RLS-dependent visibility or prepared transaction workflows in this trial. [Replica identity](https://www.postgresql.org/docs/17/logical-replication-publication.html) and [replication restrictions](https://www.postgresql.org/docs/17/logical-replication-restrictions.html) explain why schema and identity need independent validation.

## One boundary, two connections

1. Provision the publication before copying. On a database replication connection outside a transaction issue `CREATE_REPLICATION_SLOT catalog_g1 LOGICAL pgoutput (SNAPSHOT 'export')`. Save the returned consistent point S and snapshot name. Keep this connection open and idle until all imports succeed.
2. On a separate connection to that database issue `BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY`, then immediately `SET TRANSACTION SNAPSHOT '<returned name>'` before any query. Quote the server value as a literal. Verify schema under the snapshot. Stream an explicit-column COPY or cursor, bounded by memory. Any parallel readers must import this same snapshot. Close the exporting connection only after imports. Finish the SQL transaction after the copy.
3. Build hidden tenant directories. Intermediate commits are incomplete. After EOF, commit and sync all partitions and atomically persist a snapshot-complete manifest at S. Before this marker, discard any interrupted build and repeat with a fresh slot and snapshot. Clean up the old owned slot under a retention alarm. A saved snapshot name cannot resurrect the transaction.
4. Start `START_REPLICATION SLOT catalog_g1 LOGICAL <S> (proto_version '1', publication_names 'catalog_pub')`. Let the slot retain changes during COPY. No parallel application that could let a stale snapshot overwrite a new row. Abort the trial if estimated peak cluster WAL rate × (copy + catch-up + outage allowance) exceeds budget. A durable spool is a later alternative.
5. Commit a uniquely identified heartbeat after COPY. Catch up through that transaction, open and verify every reader, then publish the generation. Require a fresh heartbeat before serving after restart. Keep ingesting continuously.

The slot's [exported snapshot](https://www.postgresql.org/docs/17/logicaldecoding-explanation.html#LOGICALDECODING-SNAPSHOTS) represents the state preceding its stream. A transaction in flight at the cut becomes visible via decoding if it commits after the cut. Taking an independent SELECT snapshot then sampling current WAL can miss commits between them. See [slot lifetime and start semantics](https://www.postgresql.org/docs/17/protocol-replication.html) and [snapshot import constraints](https://www.postgresql.org/docs/17/sql-set-transaction.html).

## Ordered reducer

Use [pgoutput v1](https://www.postgresql.org/docs/17/protocol-logical-replication.html), text tuple format, no streaming of pending transactions. Pin encoding and SQL output settings. Rebuild the relation map per connection and validate every Relation message. Buffer through Commit in source order. Bound transaction size and block on overflow, never split an oversized transaction across visible commits. Use the transaction **end LSN** E in [Commit](https://www.postgresql.org/docs/17/protocol-logicalrep-message-formats.html), not XID, Begin, frame start, server WAL end or wall time.

* For each partition eligible for replay, reduce changes in message order against a batch overlay and the latest durable reader. Keep lossless typed projected fields stored privately for reconstruction. For unchanged TOAST markers inherit the previous value by exact old key, including earlier writes in this batch. SQL NULL clears a value. Missing predecessor or ambiguous key stops progress. A fresh SELECT may see a future version.
* Insert replaces by key. Update uses old key when present, otherwise new key. Delete old then add final value on same-tenant key change. Delete removes by key. Collapse to one final effect per touched key, including insert/delete/reinsert. Use validated exact term deletion before additions. Never use an analyzed ID. Cross-tenant changes, unknown tenants, incompatible DDL or TRUNCATE fence serving and trigger controlled rebuild. No skipping poison records.
* Skip complete transactions already durable **per partition** before reconstructing their rows. Still process relation metadata. Never compare numbers from different epochs. Test duplicates after publisher checkpoint rollback.

## Durable progress protocol

Let G be the last globally durable batch end and P[t] the last local commit payload per tenant (initially S). For one batch of complete transactions ending at B, serialize these steps.

1. For each changed tenant commit the final mutations with a Tantivy prepared commit payload containing generation, tenant, mapping, epoch and B. Sync referenced files, metadata and directory entries on the target filesystem. Require a readable matching commit, including after background merges. A failure with uncertain outcome requires reopen and inspection. Never continue a partially used writer.
2. After **all** changed partitions are durable, persist G=B and the expected vector of local payloads via synced temporary file, atomic same-volume rename and parent directory sync. Unchanged tenants may have P[t] below G. A heartbeat-only batch advances G without rewriting indexes.
3. Reload and validate readers, atomically swap one immutable reader set with visible frontier V=B, then send standby feedback through G. Keepalive replies repeat safe progress even under backpressure. No library auto-ack. Keep G, V, received position and server-confirmed position distinct. Return only V to readers. Acknowledge no further than durable and published progress.

| Interruption | Recovery action |
|---|---|
| Before any local commit | Reopen old commits, request G, skip E ≤ G. |
| Some P[t] ahead of G | Stay offline. Request G, skip local effects where E ≤ P[t], apply missing effects elsewhere. Do not publish or regress a payload before replay reaches at least max P and a new heartbeat. |
| Global manifest persisted, reader or feedback failed | Reopen at manifest, validate payload vector, resume G. Older redelivery is harmless. |
| Missing files, regressed payload, foreign source, lost slot, unproven failover continuity or confirmed_flush_lsn > G | Fail closed and resnapshot. PostgreSQL starts at the greater of requested and confirmed positions. Restoring an old volume alone is unsafe. |

This relies on durable atomic index commits surviving power loss, exclusive ownership and no cross-tenant row dependency. Prove these on Linux persistent volumes including merge races. If they fail, require a separately synced replay log and recoverable base before feedback, or change storage. [Tantivy evidence](../research/tantivy-analysis.md). Retain no claim of exactly-once transport or availability after media loss.

## Operations and freshness

Every second during trials, write a sequenced heartbeat using the source clock. Report latest visible sequence, source commit age with clock uncertainty, receive-to-visible delay and byte gaps separately. A timestamp on an idle product is meaningless. No heartbeat or disconnected stream means unknown freshness. Proposed trial policy denies requests after five seconds without visible heartbeat progress, immediately on known integrity faults. This is a staleness safeguard, not authorization.

Track [slot state](https://www.postgresql.org/docs/17/view-pg-replication-slots.html), current WAL minus restart_lsn, confirmed_flush_lsn, safe_wal_size, catalog xmin, source free disk, oldest snapshot, write latency, queue bytes, merge backlog and drain rate. NULL safe size does not imply safety. Set a DBA-approved WAL cap and reserve. Warn when remaining time at peak generation falls below recovery time, stop bootstrap before exhausting reserve. Throttle copy first. If apply cannot catch up, fence reads, declare generation invalid and retire its owned slot under the agreed emergency procedure before risking the primary. Rebuild after capacity correction.

For planned reindex, budget two slots and two copies plus merge space. Build a second generation from its own cut, fence old publication of readers at a common future heartbeat, verify both through that barrier, sync the active-generation pointer and swap. Drain old readers and retire old slot. Roll back only to a still synchronized generation. For incompatible schema changes schedule downtime and a fresh copy.
