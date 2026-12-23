# PostgreSQL search, visibility and replication boundaries

**Evidence.** The implementation references below pin PostgreSQL 18.0. Documentation links describe the corresponding contracts. Plan shapes and costs are workload dependent. No measurements are reported here.

## Verified mechanics

### What the index knows

[Text analysis](https://www.postgresql.org/docs/18/textsearch-controls.html) passes tokens through configured dictionaries. A `tsvector` groups normalized lexemes with optional positions and A–D weights. A `tsquery` can combine lexemes with AND, OR, negation, prefix and distance operators. Stop words can leave position gaps. Concatenating vectors shifts positions and can accidentally match a phrase across two fields. Use per-field phrase predicates if the intended semantics forbid this. Test punctuation and stemming explicitly. Route exact hyphenated SKUs through an equality index.

[GIN](https://www.postgresql.org/docs/18/gin.html) is a general inverted access method. An operator class supplies value and query key extraction and consistency checks. For text, [the operator class](https://github.com/postgres/postgres/blob/REL_18_0/src/backend/utils/adt/tsginidx.c) emits lexemes, handles prefix comparisons and can return MAYBE when weights or positions matter. The [text-search GIN index](https://www.postgresql.org/docs/18/textsearch-indexes.html) lacks the complete weighted positional vector. A candidate containing both words can fail a phrase recheck.

The [GIN implementation notes](https://github.com/postgres/postgres/blob/REL_18_0/src/backend/access/gin/README) describe a B-tree of entries. Each key has an inline posting list or a separate posting tree when it outgrows the entry. [Posting compression](https://github.com/postgres/postgres/blob/REL_18_0/src/backend/access/gin/ginpostinglist.c) stores a first TID and variable-byte differences of ordered integer representations. With fast update, pending entries defer bulk incorporation. Queries must also account for pending entries. Background cleanup or crossing a pending-list threshold can shift work onto different operations.

The [GIN handler](https://github.com/postgres/postgres/blob/REL_18_0/src/backend/access/gin/ginutil.c) supplies `amgetbitmap` and no `amgettuple`. The executor's [TIDBitmap](https://github.com/postgres/postgres/blob/REL_18_0/src/backend/nodes/tidbitmap.c) can store exact offsets or downgrade to page membership as memory gets tight. Page-level candidates need rechecking. This memory-driven loss of precision is independent of missing weights and positions. A query-time TID bitmap is distinct from GIN's on-disk posting format.

### Where ranking happens

[Ranking code](https://github.com/postgres/postgres/blob/REL_18_0/src/backend/utils/adt/tsrank.c) computes `ts_rank` from a vector, query, weights and normalization options. `ts_rank_cd` uses cover density and requires positions for useful evidence. Neither takes collection document frequencies as BM25 does. In a conventional bitmap heap scan followed by score sorting, LIMIT can bound sort memory while ranking still processes all qualifying rows. GIN does not emit results in relevance order. A selective tenant/category B-tree or sequential scan may instead win the planner's cost comparison. Record actual plans.

### Who owns visibility

PostgreSQL's [access method interface](https://www.postgresql.org/docs/18/index-functions.html) includes building, inserting, vacuuming, estimating costs and scanning. The [scan contract](https://www.postgresql.org/docs/18/index-scanning.html) separates matching TIDs from fetching visible rows and rechecking conditions. [MVCC](https://www.postgresql.org/docs/18/mvcc-intro.html) allows multiple physical versions of a logical row. An index hit alone does not establish that the version is visible to this statement.

A [CTID](https://www.postgresql.org/docs/18/ddl-system-columns.html) identifies a physical version in one relation. The [page layout](https://www.postgresql.org/docs/18/storage-page-layout.html) uses a block number and a line-pointer index, so movement within a page need not invalidate the pointer. An UPDATE can create a new CTID, VACUUM FULL can rewrite the relation and freed locations can be reused. With [HOT](https://www.postgresql.org/docs/18/storage-hot.html), updates that leave columns used by non-summarizing indexes unchanged and fit on the page can avoid new index entries. The original index pointer can lead through a chain to a visible version. Indexing frequently changed price or stock fields can change HOT eligibility. Account for this in write tests.

### What survives outside PostgreSQL

[Logical replication](https://www.postgresql.org/docs/18/logical-replication.html) conveys changes by replica identity. A [publication](https://www.postgresql.org/docs/18/logical-replication-publication.html) defines tables and operations. A [logical slot](https://www.postgresql.org/docs/18/logicaldecoding-explanation.html) retains decoding state and required WAL independently of an active connection. The slot can replay records after a server crash. Its exported snapshot is the boundary between bulk copy and decoding. Capturing the WAL head separately from a SELECT snapshot gives no such guarantee.

For example, if the scan sees a product and a concurrent DELETE commits before an independently sampled start LSN, replication from that LSN can leave a permanent ghost. Conversely, replaying older changes over a newer snapshot can resurrect obsolete state. Use the [snapshot and CDC protocol](../architecture/indexing-pipeline.md) and track a durable source position independently of the reader position. [Logical replication restrictions](https://www.postgresql.org/docs/18/logical-replication-restrictions.html) include no general DDL replication. Schema compatibility must be checked explicitly. PostgreSQL visibility rules, user permissions and RLS policies do not automatically accompany the indexed copy.

## Recommended comparator and falsifiable hypotheses

* Persist a position-bearing weighted vector using an explicit text configuration, with GIN plus appropriate tenant/filter B-trees and a tenant/SKU equality index. Normalize NULL text to empty. Preserve comparable tokenization and field boundaries. Report membership parity separately from relevance. A `ts_rank_cd` comparison is a product comparison, not a BM25 microbenchmark.
* Test rare conjunctions and common disjunctions at fixed K with different tenant selectivities. A common term may move cost from index lookup to heap access and ranking. Inspect `EXPLAIN (ANALYZE, BUFFERS, VERBOSE)` on diagnostic runs for exact/lossy blocks, rechecks, rows entering the sort and scan choices. Compare warm and cold runs and vary `work_mem` separately.
* During concurrent writes, record pending-list growth, cleanup, WAL volume, HOT fraction, vacuum work and transaction tails. Compare the same source with and without indexes and logical decoding enabled. A read advantage that consumes the source's write budget is not a product win.
