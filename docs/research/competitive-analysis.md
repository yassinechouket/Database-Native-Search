# Which incumbent should a customer keep?

**Decision hypothesis.** The strongest potential fit is a managed PostgreSQL catalog with stable tenant ownership, frequent ranked and filtered queries, and tolerance for measured replication lag. The weakest fit is an application needing transactional joins, immediate ACL changes or multi-node failover on day one.

| System and verified mechanism | Why keep it | What our trial must show |
|---|---|---|
| [PostgreSQL GIN](postgres-internals.md) retrieves lexeme candidates, then SQL can rank matching vectors | Existing SQL, transactional freshness, direct access to policies and joins | Lower ranked-query tails or less OLTP interference after paying for CDC and duplicated storage. Include rare lookups where a B-tree may suffice. |
| [ParadeDB](paradedb-analysis.md) integrates a Tantivy fork into PostgreSQL storage and execution | BM25 and SQL pushdown without maintaining a separate stream | Lower primary CPU, I/O or write tails at comparable relevance and total budget. If native search meets both budgets, its consistency is a strong reason to stay. |
| [TIN](tin-architecture.md) uses heap-aware postings and PostgreSQL visibility | Hosted native integration where available | Compare only with actual TIN, matching version and scoring mode. [Lead](lead-codebase-analysis.md) is a compatibility fixture. |
| [Embedded Tantivy](tantivy-analysis.md) | An application able to own synchronization can embed it directly | Quantify additional cost of access control, HTTP, recovery and lag monitoring versus the same library in process. |
| [OpenSearch](https://github.com/opensearch-project/OpenSearch) offers [Lucene BM25](https://docs.opensearch.org/latest/search-plugins/keyword-search/), [Boolean filters](https://docs.opensearch.org/latest/query-dsl/compound/bool/) and [bulk writes](https://docs.opensearch.org/latest/api-reference/document-apis/bulk/) | Existing operational team, distributed capacity and broader query requirements | Match freshness, durability and result quality. Measure total resources and recovery effort including ingestion. Compare single-node configurations first. Never imply HA equivalence. |

## Managed PostgreSQL feasibility

[Amazon RDS](https://docs.aws.amazon.com/AmazonRDS/latest/UserGuide/PostgreSQL.Concepts.General.FeatureSupport.LogicalReplication.html) documents a static rds.logical_replication setting, reboot, administrator setup and rds_replication role. This establishes a possible path, not a tested installation. For each provider and tier record version, primary endpoint, TLS, direct replication protocol access, snapshot import, slot limits, idle timeout, retention controls and promotion behavior. Run a disposable slot/import/reconnect/drain/retire test with the actual service role. Reject a transaction-only pooler for this connection. Neither custom extension support nor failover slot continuity can be inferred from ordinary SQL access.

## Dependency review

* Start with the [inspected MIT Tantivy revision](tantivy-analysis.md). Treat Lead and the reviewed ParadeDB workspace as AGPL comparison targets. Do not vendor their implementations. Verify exact licenses and feature graphs in Cargo.lock before distribution.
* [tokio-postgres](https://docs.rs/tokio-postgres/latest/tokio_postgres/struct.Client.html) exposes COPY OUT and suits a single asynchronous snapshot session. SQLx is an alternative for typed SQL. Neither a pool nor ordinary COPY proves bidirectional replication support. [pgwire-replication](https://docs.rs/crate/pgwire-replication/latest) documents explicit progress control. Treat it as an unselected candidate. Verify slot export lifetime, CopyBoth, tuple decoding, TLS, backpressure and status frames with a real server. Do not copy examples acknowledging the server WAL head.
* [Axum](https://github.com/tokio-rs/axum), [Serde](https://github.com/serde-rs/serde) and [rust-postgres](https://github.com/rust-postgres/rust-postgres) are candidates for the later HTTP, configuration and SQL layers. Keep blocking search off async executors. Check MSRV, maintenance, TLS features, license notices and transitive dependencies at pinning. No dependency lock or driver compatibility claim yet.
* Prefer private Prometheus-compatible counters and histograms first. Add OpenTelemetry only for sampled cross-component timing with redaction. Use property tests for replay and scoped queries, Criterion for isolated hot loops, and an independent open-loop driver for service tails.

See the [measurement protocol](../benchmarks/benchmark-methodology.md). Include Azure AI Search only when a customer uses it and billing, region, semantics and service tier can be reported separately.
