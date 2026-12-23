# Decision brief for the first catalog

**Proposed for review · 2026-12-20.** Start with a local million-row experiment. The product hypothesis is that customers can sustain filtered ranked retrieval during catalog writes with less primary database impact than native search and less operating effort than a separate cluster. This was the initial design. See the [foundation review](../foundation.md) for measured behavior, limits and remaining work.

## What the evidence changes

* [TIN](../research/tin-architecture.md) groups heap addresses by page and slot. Its heap locality and visibility shortcuts require PostgreSQL. Test dense local masks only if profiling warrants them. [Lead](../research/lead-codebase-analysis.md) exercises SQL compatibility and cannot substitute for TIN measurements.
* [GIN and PostgreSQL](../research/postgres-internals.md) provide transactional candidate retrieval. [ParadeDB](../research/paradedb-analysis.md) connects a Tantivy fork to PostgreSQL storage, planner and tuple visibility. An external engine must explicitly own its copy, visibility boundary and permissions.
* [Tantivy](../research/tantivy-analysis.md) supplies the durable-index primitives, scoring and iterators. [Algorithm choices](../research/search-algorithms.md) concentrate custom work on policy and measurement. See [competitive analysis](../research/competitive-analysis.md) for when to keep an existing system.

## Component boundaries

```text
Customer network                         One Linux container, one durable volume
PG primary ── SQL snapshot ─┐
           ── pgoutput ─────┴→ ordered reducer → tenant writers → indexes + manifest
           ←── safe feedback ───── coordinator ← commit verification    │
                                                 │                     │
App → authentication → scoped query compiler → pinned reader set ← manual reload
                                             → ranked, projected response
Local configuration + secret references → startup checks    metrics → private scrape
```

One process, bounded queues, dedicated blocking workers with separate query and indexing budgets. No broker, hosted service, network filesystem or distributed consensus. Reads pin an immutable set while the next batch builds. PostgreSQL remains authoritative. Search is eventually consistent. A failed host may require a complete rebuild. A locally cached mapping is sufficient to operate. See [pipeline](indexing-pipeline.md), [query path](query-execution.md) and [isolation](tenant-isolation.md).

## Proposed Cargo workspace

```text
Cargo.toml, Cargo.lock
crates/catalog/      typed rows, keys, analyzer policy, scoped query model, change batches
crates/search/       Tantivy schema, reducer, commits, readers, collection
tools/bench/         JSONL import, oracle, workload replay and measurement
crates/postgres/     later, discovery, COPY, pgoutput, feedback
bins/searchd/        later, orchestration, manifest, HTTP, health and metrics
```

Only the first three members for milestone one. Both adapters depend on catalog. The binary owns progress and connects them. Keep database decoding outside search. Encode the stable source UUID, configured table UUID and ordered typed PK components with explicit type tags and lengths in an exact field. Preserve tenant as a checked routing field. Associate an epoch and transaction position with batches. Relation OIDs detect drift, CTIDs and segment ordinals never appear as public keys. Use integer cents, booleans, validated UTF-8 and explicit missing values. Reject lossy conversions. Version schema, normalization and weights independently.

## Review queue

1. [External deployment](adr/001-deployment.md) and [Tantivy](adr/002-engine.md)
2. [Identity and isolation](adr/003-identity.md) and [query contract](adr/004-retrieval.md)
3. [Snapshot and stream](adr/005-bootstrap.md) and [durability](adr/006-recovery.md)

## First three experiments in priority order

1. **Local retrieval.** Generate the [fixture](../benchmarks/workload-definition.md). Index one million products. Compare exhaustive and optimized top K across pure and filtered queries. Require exact membership modulo tied scores, valid scope, reopen equivalence and measured latency, relevance, RAM and storage before connector investment.
2. **Concurrent changes.** Replay local changes at several commit cadences. Compare ten indexes against a shared filtered control. Test isolation, score drift, stale deletes, memory and merge tails. Run identical static GIN, ParadeDB and OpenSearch queries to establish the competitive baseline. Stop for any scope error or unexplained rank mismatch.
3. **Cutover and recovery.** Exercise the [failure matrix](../benchmarks/benchmark-methodology.md) on real PostgreSQL with concurrent writes and heartbeat barriers. Require zero missing, duplicate, stale or unauthorized rows at convergence and bounded WAL. Run the mixed competitor comparison only after that passes.

## Implementation order after review

| Priority | Deliverable | Exit gate |
|---|---|---|
| 1 | Local importer, schema, scoped compiler, oracle, reproducible benchmark CLI | Experiments 1–2, report per query class and tenant size |
| 2 | Restricted connection, discovery and configuration validator, snapshot, reducer, checkpoints, instrumentation | Experiment 3 including recovery under disk pressure |
| 3 | Private API, authentication, quotas, freshness, operational commands and Docker example | Independent developer can onboard, search, rotate credentials and recover. Isolation suite passes. |
| 4 | Labeled relevance tuning, phrase, bounded typo fallback, autocomplete, highlighting | Each feature demonstrates incremental benefit and acceptable tail cost |
| 5 | Optimize only measured bottlenecks, repeat fair cost comparison | Proceed only for a demonstrated customer advantage |

## Unresolved risks and stop conditions

* Can the replication client preserve an exported snapshot, decode TOAST correctly and withhold every unsafe acknowledgement? Inspect wire traces before choosing it.
* Can the volume preserve synced commits across merge races and power loss? A single counterexample blocks WAL feedback.
* Can a managed primary tolerate slot retention, a long snapshot and rebuilding two copies? Reject deployments without measured headroom and a slot cleanup owner.
* Can tenant-local writers fit the memory, file and merge budgets? Can stale deletes be tolerated? Reject mutable ownership or immediate revocation requirements without a synchronous authorization path.
* Do filtered plans preserve exact scores at competitive p99 under churn? Do synthetic gains survive real text, labels and cost accounting? Without that evidence, recommend the simplest incumbent.
