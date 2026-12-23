# Database-Native Search Platform — PRD

**Working name:** TBD  
**Document status:** Initial product definition / research-backed proposal  
**Version:** 0.1  
**Date:** December 2026  
**Primary implementation language:** Rust  
**Initial database target:** PostgreSQL  
**Future targets:** MySQL, SQL Server  
**Deployment direction:** Private data plane in the customer's cloud; hosted control plane as a later product layer.

---

## 1. Executive summary

We want to build a high-performance search platform that makes searching relational application data fast, relevant, secure, and straightforward to operate.

Today, teams often outgrow basic SQL `LIKE` queries or built-in full-text search. They introduce Elasticsearch, OpenSearch, Azure AI Search, or another external search service.

That creates another system to deploy and maintain, duplicate data to synchronize, additional infrastructure costs, and new security and consistency concerns.

Our product aims to solve this problem.

It will provide a dedicated search engine optimized for application data that already exists in relational databases. It will combine advanced full-text retrieval, ranking, filtering, incremental indexing, and database-aware optimizations.

**Product promise:**

> Search your relational data with the speed and relevance of a dedicated search engine, without the operational complexity of maintaining a separate search infrastructure.

We should not initially try to replace every capability of Elasticsearch or Azure AI Search. Our first objective is to become exceptionally good at relational application search.

## 2. Problem statement

Consider a B2B SaaS platform with:

- 500,000 products.
- 100,000 suppliers.
- 2 million customers and related records.
- Multiple tenants.
- Frequent updates to prices, descriptions, names, categories, and availability.

A user searches for:

`industrial stainless steel pump 2 inch`

The application needs to:
1. Find relevant products even if the wording is not identical.
2. Rank the best matches.
3. Apply tenant, category, availability, and price filters.
4. Return results with low latency.
5. Keep results reasonably fresh after database updates.
6. Prevent one tenant from seeing another tenant's records.

A naive SQL query might use:

```sql
SELECT *
FROM products
WHERE tenant_id = $1
  AND (
    name ILIKE '%industrial%'
    OR description ILIKE '%industrial%'
  )
LIMIT 20;
```

This approach has limitations:

- Leading-wildcard searches are difficult to optimize with ordinary B-tree indexes.
- Multiple terms and fields require increasingly complicated query logic.
- Ranking is usually basic or application-specific.
- Fuzzy matching, phrase queries, and relevance tuning are difficult.
- Large datasets and concurrent writes can become expensive.

An external search engine can solve many of these problems, but introduces another infrastructure system and a synchronization problem.

**The opportunity:** provide search capabilities designed around relational data and its operational constraints.

## 3. Target users and initial market

### Primary customers

B2B SaaS companies with relational databases and search-heavy application workflows.

Examples:

| Industry | Search use case |
|---|---|
| Procurement | Suppliers, products, purchase orders |
| E-commerce | Product catalogs, attributes, descriptions |
| ERP | Customers, invoices, inventory, vendors |
| CRM | Accounts, contacts, opportunities |
| Logistics | Shipments, locations, references |
| Manufacturing | Parts, specifications, materials |

### Initial ideal customer profile

- PostgreSQL-backed SaaS product.
- Hundreds of thousands to tens of millions of searchable records.
- Frequent writes and updates.
- Multiple tenants or business entities.
- Search is part of the main application experience.
- Existing SQL search is too slow or insufficiently relevant.
- Existing external search infrastructure is expensive or operationally inconvenient.

### Initial positioning

Start with PostgreSQL-backed B2B SaaS applications, especially catalog and entity search.

Do not start by promising to index every database and every kind of document. Prove one demanding use case first.

## 4. Product goals

### Primary goals

1. **Very low search latency:** optimize for p95 and p99, not just average latency.
2. **High relevance:** return the most useful results, not merely matching records.
3. **Database-aware indexing:** support initial snapshots and incremental changes.
4. **Efficient filtering:** combine full-text search with structured filters.
5. **Tenant isolation:** prevent cross-tenant access at the indexing and query layers.
6. **Low operational overhead:** make deployment, configuration, and recovery straightforward.
7. **Predictable resource consumption:** measure CPU, memory, storage, and indexing overhead.
8. **Extensibility:** design a portable search core with database-specific adapters.

### Secondary goals

- Faceted search and aggregations.
- Typo tolerance and fuzzy matching.
- Search analytics.
- Query explanations and relevance debugging.
- Hybrid lexical and semantic retrieval.
- Additional database connectors.

### Non-goals for the first version

- General-purpose document search over arbitrary PDFs and office files.
- OCR and document extraction.
- Full enterprise RAG platform.
- Distributed global search across arbitrary clusters.
- Replacing the transactional database.
- Building a universal SQL query engine.
- Supporting every database from the first release.

## 5. Core user experience

A developer should be able to connect a database, choose what to index, and start searching without becoming a search-engine specialist.

### Example onboarding workflow

1. Create a project.
2. Connect a PostgreSQL database using a restricted database role.
3. Select a schema and table.
4. Choose searchable fields and their weights.
5. Configure tenant and filter fields.
6. Start the initial indexing process.
7. Wait until the index becomes ready.
8. Search through an API or SDK.
9. Monitor indexing lag, query latency, and resource consumption.

### Example index configuration

```yaml
index:
  name: products
  source:
    database: production
    schema: public
    table: products
    primary_key: id

  searchable_fields:
    - name: name
      type: text
      weight: 4.0

    - name: sku
      type: keyword
      weight: 5.0

    - name: brand
      type: text
      weight: 2.5

    - name: description
      type: text
      weight: 1.0

    - name: category
      type: text
      weight: 2.0

  filters:
    - tenant_id
    - category_id
    - price
    - available

  tenant:
    field: tenant_id
    isolation: enforced
```

The configuration above is illustrative. The final schema and configuration format should be designed after investigating the database adapter and query requirements.

### Example search request

```http
POST /v1/indexes/products/search
Content-Type: application/json
```

```json
{
  "query": "industrial stainless steel pump 2 inch",
  "limit": 20,
  "filters": {
    "tenant_id": "tenant_123",
    "available": true,
    "category_id": ["pumps", "industrial"]
  },
  "sort": [
    { "field": "_score", "order": "desc" }
  ]
}
```

Example response:

```json
{
  "results": [
    {
      "id": "product_901",
      "score": 12.83,
      "document": {
        "name": "Industrial Stainless Steel Pump",
        "sku": "PUMP-SS-002",
        "category": "Industrial Pumps"
      },
      "highlights": {
        "name": [
          "Industrial <em>Stainless Steel Pump</em>"
        ]
      }
    }
  ],
  "total": 124,
  "took_ms": 4.2,
  "indexing": {
    "freshness_lag_ms": 320
  }
}
```

These numbers are illustrative, not benchmark claims or performance guarantees.

## 6. Functional requirements

### P0 — Required for the first usable MVP

| ID | Requirement | Description |
|---|---|---|
| FR-001 | PostgreSQL connection | Connect securely to a PostgreSQL database. |
| FR-002 | Schema discovery | Discover tables, columns, primary keys, and supported data types. |
| FR-003 | Index configuration | Select source tables and searchable/filterable fields. |
| FR-004 | Initial snapshot | Build an index from existing records. |
| FR-005 | Incremental updates | Consume database changes and update the index. |
| FR-006 | Full-text search | Search multiple fields using tokenized queries. |
| FR-007 | BM25 ranking | Rank results using a relevance scoring algorithm. |
| FR-008 | Structured filtering | Combine text queries with exact-match and range filters. |
| FR-009 | Top-K retrieval | Efficiently return the best N results. |
| FR-010 | Tenant isolation | Enforce tenant restrictions in the search execution layer. |
| FR-011 | Deletes and updates | Reflect changes and deletions in indexed documents. |
| FR-012 | API | Expose search through a documented HTTP API. |
| FR-013 | Recovery | Resume indexing after interruptions without losing acknowledged changes. |
| FR-014 | Observability | Expose query latency, indexing throughput, errors, and replication lag. |

### P1 — Important shortly after MVP

- Phrase and proximity queries.
- Typo tolerance and fuzzy matching.
- Prefix and autocomplete search.
- Search result highlighting.
- Field-level boosting.
- Facets and aggregations.
- Sorting on numeric, date, and keyword fields.
- Query explanations.
- Index rebuilds without unacceptable search downtime.
- Schema-change handling.
- Multiple indexes per database.
- Search SDK for at least one application language.

### P2 — Future capabilities

- Hybrid lexical and vector retrieval.
- Semantic ranking and reranking.
- Multi-database support.
- Advanced relevance tuning.
- Search analytics and query suggestions.
- Distributed indexing and search.
- Automated index optimization recommendations.

## 7. Search algorithms and retrieval techniques

This is one of the most important parts of the product.

We should investigate multiple algorithms and retrieval strategies rather than choosing one based on popularity.

### 7.1 Inverted index

**Priority: P0**

The foundation of traditional full-text search.

Instead of scanning every document for every query, build a mapping from terms to the documents that contain them.

Example documents:

| Document | Content |
|---|---|
| D1 | Industrial stainless steel pump |
| D2 | Stainless steel water valve |
| D3 | Industrial hydraulic pump |

An inverted index:

```text
industrial  -> [D1, D3]
stainless   -> [D1, D2]
steel       -> [D1, D2]
pump        -> [D1, D3]
water       -> [D2]
valve       -> [D2]
hydraulic   -> [D3]
```

For a query containing `industrial pump`, the engine can intersect the corresponding postings lists instead of scanning every document.

Investigate:

- Term dictionaries.
- Posting lists.
- Term frequencies.
- Document frequencies.
- Positional postings.
- Posting compression.
- Skip structures.
- Segment organization.

Reference:
- PostgreSQL GIN index documentation: https://www.postgresql.org/docs/current/gin.html
- PlanetScale's search-engine anatomy: https://planetscale.com/blog/anatomy-of-a-postgres-search-engine

### 7.2 BM25 ranking

**Priority: P0**

BM25 is a strong baseline for ranking documents by lexical relevance.

It considers:

- How often a query term appears in a document.
- How rare the term is across the corpus.
- How long the document is.
- The average document length.

The intuition:

- A rare term should generally contribute more than a common term.
- A document mentioning a query term multiple times can be more relevant.
- Repeating a term indefinitely should not increase its score without limit.
- Long documents should not automatically dominate short ones.

A common BM25 formulation is:

\[
\operatorname{IDF}(q_i)=
\ln\left(
1+\frac{N-n(q_i)+0.5}{n(q_i)+0.5}
\right)
\]

\[
\operatorname{BM25}(D,Q)=
\sum_{q_i \in Q}
\operatorname{IDF}(q_i)
\cdot
\frac{
f(q_i,D)(k_1+1)
}{
f(q_i,D)+k_1
\left(
1-b+b\frac{|D|}{avgdl}
\right)
}
\]

Where:

- \(N\): number of documents.
- \(n(q_i)\): number of documents containing term \(q_i\).
- \(f(q_i,D)\): frequency of term \(q_i\) in document \(D\).
- \(|D|\): document length.
- \(avgdl\): average document length.
- \(k_1\) and \(b\): ranking parameters.

We should support field-specific weighting too.

Example:

```text
name        weight = 4.0
sku         weight = 5.0
brand       weight = 2.5
category    weight = 2.0
description weight = 1.0
```

A SKU match should usually matter more than a weak match in a long description.

Investigate:
- BM25 and BM25F.
- Field length normalization.
- Field boosts.
- Corpus statistics.
- Per-segment versus global scoring statistics.
- Block-max WAND and other top-K optimizations.

References:
- PlanetScale BM25 explanation: https://planetscale.com/blog/anatomy-of-a-postgres-search-engine
- Tantivy: https://github.com/quickwit-oss/tantivy
- Apache Lucene: https://lucene.apache.org/

### 7.3 Boolean retrieval

**Priority: P0**

Support logical query operators:

```text
industrial AND pump
industrial OR hydraulic
industrial AND NOT used
```

Useful for applications where users need precise matching.

Investigate efficient postings-list intersection and union. In particular, process smaller or more selective postings lists early where the execution plan benefits from it.

### 7.4 Phrase and positional search

**Priority: P1**

Example:

```text
"stainless steel pump"
```

This should distinguish documents containing the phrase from documents containing the same words in unrelated positions.

Store token positions in postings when phrase search is enabled.

Investigate the storage and performance trade-off between indexing term frequency only and storing positions as well.

### 7.5 Fuzzy search

**Priority: P1**

Handle spelling mistakes:

```text
stainles steel pum
```

Potential approaches:

- Levenshtein edit distance.
- Damerau-Levenshtein distance.
- Fuzzy term expansion.
- N-gram indexes.
- Character-level matching.

Do not automatically apply expensive fuzzy expansion to every query. Use it selectively, with limits on the number of expansions and a clear fallback strategy.

### 7.6 Prefix and autocomplete

**Priority: P1**

Example:

```text
indus
```

Should suggest:

- Industrial pump.
- Industrial valve.
- Industrial compressor.

Investigate:

- Prefix dictionaries.
- Trie-based structures.
- Finite-state transducers.
- Edge n-grams.
- Dedicated autocomplete fields.

Autocomplete has different latency and relevance requirements from full-text search, so benchmark it separately.

### 7.7 Top-K retrieval optimizations

**Priority: P0**

Most application searches request a small number of results, such as the top 10 or 20.

We should avoid calculating exact scores for every matching document when we can safely prove that some candidates cannot enter the top-K.

Investigate:

- Block-Max WAND.
- WAND.
- MaxScore.
- Block-level score upper bounds.
- Skip lists.
- Early termination.
- Candidate pruning.

This is particularly important for large datasets with common search terms.

Reference:
- Tantivy: https://github.com/quickwit-oss/tantivy
- Lucene: https://lucene.apache.org/

### 7.8 Bitmaps and SIMD

**Priority: Research early; implement only when justified**

PlanetScale TIN uses a particularly interesting approach.

Instead of conventional sequential search document identifiers, it uses PostgreSQL CTIDs as document identifiers.

Its two-level bitmap representation identifies:

1. Which database pages contain a term.
2. Which tuple positions within those pages match.

The engine can intersect or union page-level bitmaps before examining their smaller offset-level bitmaps.

TIN also uses SIMD-capable CPU operations and population counts to accelerate bitmap operations.

Why this is interesting:

- Avoids a separate mapping from search document IDs to PostgreSQL CTIDs.
- Makes certain Boolean operations compact and efficient.
- Can produce matching tuples in physical heap order.
- Can reduce the work required to examine irrelevant pages.

**Important:** CTID is PostgreSQL-specific and changes when tuples are updated or physically rewritten. It is not a portable identifier for MySQL or SQL Server.

We should investigate whether a similar bitmap representation is beneficial in our external search engine, and compare it against conventional compressed postings lists.

Do not assume TIN's exact representation is the right one for our architecture.

Reference:
- https://planetscale.com/blog/introducing-tin

### 7.9 Hybrid search — future

Combine lexical relevance with semantic similarity.

For example, a user searches:

`equipment for moving liquids`

A lexical engine might miss a product described as a `centrifugal transfer pump`.

A vector retrieval system may identify the semantic relationship.

Potential approaches:

- BM25 plus vector similarity.
- Reciprocal Rank Fusion (RRF).
- Weighted score combination.
- Candidate retrieval followed by reranking.

This is not a first-release requirement. We should first make lexical search excellent and measure where it fails.

---

## 8. Index architecture

We need to investigate two broad implementation paths.

### Option A: Use an existing Rust search engine

Use Tantivy as the initial search engine.

Advantages:
- Mature inverted-index implementation.
- BM25.
- Tokenizers and query parsing.
- Incremental indexing.
- Segment management.
- Compression and fast fields.
- Less time spent rebuilding established search primitives.

Disadvantages:
- Its internal design may not match our database-aware optimization goals.
- We may need custom indexing, filtering, consistency, or storage layers.
- We need to understand its operational behavior under continuous database updates.

### Option B: Build a custom search core

Implement our own index format and retrieval engine.

Advantages:
- Complete control over storage and execution.
- Opportunity for database-aware data structures.
- Ability to optimize specific workloads.

Disadvantages:
- Substantial engineering effort.
- Harder correctness and recovery requirements.
- Risk of recreating years of Lucene/Tantivy engineering.

**Initial decision:** use Tantivy as the baseline and benchmark it before considering a custom engine.

A custom engine should only be justified by measured shortcomings.

### Segment lifecycle

Investigate a segmented index architecture.

```text
                 Incoming documents
                         |
                         v
                  Mutable segment
                         |
                         v
                Immutable segments
                         |
                         v
                 Background merge
                         |
                         v
                  Optimized index
```

The reasoning:

- Mutable segments accept new documents efficiently.
- Immutable segments are optimized for reads.
- Deletes and updates can initially be represented by tombstones or versioned records.
- Background compaction merges segments and reclaims obsolete data.

We must measure the impact of merges on search latency, indexing throughput, disk usage, and write amplification.

Reference:
- https://github.com/quickwit-oss/tantivy
- https://planetscale.com/blog/anatomy-of-a-postgres-search-engine

## 9. Database integration and consistency

### Initial architecture

For the first version, use an external Rust data plane connected to PostgreSQL.

```text
                 Customer application
                          |
                          v
                    Search API
                          |
                          v
                 Rust Search Engine
                  /       |       \
                 /        |        \
              Query    Ranking   Filters
                 \        |        /
                  \       |       /
                    Search Index
                          ^
                          |
                  Indexing pipeline
                          ^
                          |
                PostgreSQL connector
                          ^
                          |
               PostgreSQL database
```

The database remains the source of truth.

The connector must support:

1. Initial snapshot.
2. Change-data capture (CDC).
3. Inserts.
4. Updates.
5. Deletes.
6. Checkpointing.
7. Recovery.
8. Schema changes.
9. Reindexing.

### Initial snapshot and CDC correctness

A critical problem is avoiding a gap between the initial database snapshot and the change stream.

The agent must investigate how to establish a consistent snapshot and replication position, then ensure changes occurring during snapshot creation are not lost or applied incorrectly.

PostgreSQL logical replication and replication-slot behavior must be studied carefully.

Requirements:

- Durable replication checkpoints.
- Idempotent event processing.
- Correct handling of duplicate events.
- Recovery after process crashes.
- Monitoring of WAL retention and replication lag.
- Backpressure when indexing cannot keep up.
- Rebuild procedures.
- Explicit freshness guarantees.

Reference:
- https://www.postgresql.org/docs/current/logical-replication.html

### Consistency contract

The external data-plane mode will initially provide eventual consistency.

We must expose indexing lag so customers can understand how fresh their search results are.

Do not claim transactional consistency in this mode.

A future PostgreSQL-native extension could provide a different consistency model, but managed PostgreSQL providers may restrict custom extensions.

We should evaluate two deployment modes independently:

| Property | External data plane | Native database extension |
|---|---|---|
| Managed DB compatibility | Potentially broad | Depends on provider |
| Search compute isolation | Stronger | Shares database resources |
| Data duplication | Yes | Potentially less |
| Synchronization | CDC required | Can integrate with DB transactions |
| Operational complexity | Additional service | Extension lifecycle |
| Consistency | Depends on CDC design | Can support transactional integration |

Do not assume either mode is automatically faster or cheaper. Benchmark them.

## 10. Tenant isolation and security

Security is a core product requirement, not a feature to add later.

Requirements:

- Use least-privilege database credentials.
- Encrypt credentials and secrets.
- Support private network connectivity.
- Authenticate search API requests.
- Enforce tenant scope server-side.
- Never trust an arbitrary client-supplied tenant ID as the sole authorization mechanism.
- Prevent cross-tenant retrieval and aggregation.
- Ensure deletes and access-control changes propagate to the index.
- Isolate customer data at the appropriate index, segment, or partition boundary.
- Audit administrative operations.
- Support credential rotation.

We must investigate whether per-tenant index partitioning, filtered shared indexes, or separate indexes are appropriate for different workload sizes.

Tenant isolation must be tested with adversarial queries, not only normal application requests.

## 11. Performance requirements and benchmarks

"Super fast" must become measurable.

The following are **initial engineering targets**, not proven guarantees. They should be revised after building a baseline and choosing a defined hardware profile.

### Initial performance objectives

| Metric | Initial target |
|---|---:|
| Simple exact/keyword search | p95 ≤ 5 ms |
| Typical full-text top-20 search | p95 ≤ 20 ms |
| Typical full-text top-20 search | p99 ≤ 50 ms |
| Search API overhead, excluding network | ≤ 2 ms target |
| Incremental indexing | Sustain representative customer write rate |
| Search availability during indexing | No planned downtime |
| Crash recovery | Resume from durable checkpoints |
| Tenant isolation | Zero cross-tenant result leakage |

Latency should be measured inside the data plane and separately end-to-end from the application.

### Benchmark datasets

Start with:

- 100,000 records.
- 1 million records.
- 10 million records.

Use realistic entity schemas, text lengths, field distributions, and tenant distributions.

Include:
- Product names.
- SKUs.
- Brands.
- Descriptions.
- Categories.
- Numeric and date fields.
- Tenant identifiers.
- Availability and status fields.

Use generated datasets initially, then validate with anonymized real-world traces if available.

### Benchmark competitors

Compare equivalent workloads against:

1. PostgreSQL built-in full-text search with GIN.
2. ParadeDB / pg_search.
3. Tantivy baseline.
4. OpenSearch.
5. Azure AI Search where applicable.
6. TIN where access and deployment conditions permit.

Do not compare different hardware, query semantics, or indexing configurations and then present the result as a fair performance win.

### Required benchmark metrics

- p50, p95, and p99 search latency.
- Queries per second.
- CPU usage.
- Memory usage.
- Disk usage and index size.
- Indexing throughput.
- CDC lag.
- Database CPU and I/O overhead.
- Write latency impact on the source database.
- Rebuild duration.
- Recovery time.
- Query relevance.

### Relevance evaluation

Speed without relevance is not a good search product.

Build a labelled query dataset and evaluate:

- NDCG@10.
- MRR.
- Recall@K.
- Precision@K.

Include exact matches, partial matches, typo queries, phrase queries, rare terms, and ambiguous queries.

We should retain a set of representative search queries and expected results as a regression benchmark.

## 12. Architecture proposal

### Logical components

```text
                 CONTROL PLANE
       (configuration, provisioning, management)
                         |
                         v
                 DATA PLANE
       (deployed in customer cloud/environment)

  +------------------------------------------------+
  |                                                |
  |  PostgreSQL Adapter                            |
  |       |                                        |
  |  Snapshot + CDC                                |
  |       |                                        |
  |  Canonical Document Model                      |
  |       |                                        |
  |  Indexing Pipeline                             |
  |       |                                        |
  |  Rust Search Core                              |
  |       |                                        |
  |  Index Storage                                 |
  |       |                                        |
  |  Query API                                     |
  |                                                |
  +------------------------------------------------+
```

### Control plane responsibilities

- Projects and organizations.
- Database connection configuration.
- Index definitions.
- Deployment configuration.
- Credentials and permissions.
- Index lifecycle.
- Health monitoring.
- Usage and billing.
- Audit logs.

The control plane should not be required for every search request.

The data plane must continue operating with cached configuration if the control plane becomes temporarily unavailable.

### Data plane responsibilities

- Database connectivity.
- Snapshot and CDC.
- Document transformation.
- Index creation and updates.
- Query parsing.
- Retrieval and ranking.
- Filtering and aggregation.
- Tenant enforcement.
- Index storage and compaction.
- Search metrics.

### Canonical document model

We need a portable representation that is independent of PostgreSQL's physical row identifiers.

Example:

```rust
struct Document {
    document_id: String,
    tenant_id: Option<String>,
    source_database_id: String,
    source_table: String,
    source_primary_key: String,
    source_version: u64,
    fields: Vec<IndexedField>,
}
```

This is illustrative. The final design must consider memory layout, serialization cost, field typing, versioning, and update semantics.

Use logical document identity as the portable foundation.

Investigate database-specific optimizations separately. PostgreSQL CTID may be useful in a native PostgreSQL implementation, but it must not become a cross-database abstraction.

## 13. Suggested technology investigation

| Area | Candidate | Reason to investigate |
|---|---|---|
| Core language | Rust | Performance, memory safety, portability |
| Search engine | Tantivy | Existing inverted index and BM25 implementation |
| Search theory | Apache Lucene | Mature search architecture and algorithms |
| PostgreSQL integration | SQLx / tokio-postgres | Database connectivity |
| CDC | PostgreSQL logical replication | Incremental updates |
| API | Axum | Rust HTTP API |
| Serialization | Serde | Configuration and API models |
| Storage | Tantivy directory / custom storage | Index persistence |
| Metrics | Prometheus-compatible metrics | Operational visibility |
| Tracing | OpenTelemetry | Distributed observability |
| Testing | Criterion, proptest | Performance and correctness |
| Benchmarking | Custom reproducible harness | Fair comparisons |

These are candidates, not final technology decisions. The agent should investigate compatibility, maturity, licensing, and operational trade-offs before selecting dependencies.

## 14. MVP implementation roadmap

### Phase 0 — Research and technical validation

Deliverables:

- Understand TIN's architecture and design decisions.
- Study Tantivy's index architecture.
- Compare PostgreSQL GIN and ParadeDB.
- Build a reproducible benchmark dataset.
- Define initial query workloads.
- Decide whether Tantivy can serve as the initial search core.
- Document the first architectural decisions and trade-offs.

Exit criteria:

We can explain how the candidate engines index, rank, filter, update, and retrieve documents—and have a benchmark plan that can expose their limitations.

### Phase 1 — Standalone Rust search prototype

Build a search engine over local documents without database integration.

Features:

- Document indexing.
- Multiple text fields.
- Inverted index.
- BM25.
- Boolean queries.
- Structured filters.
- Top-K retrieval.
- Persistent index.
- Basic benchmarks.

Use Tantivy first as the baseline.

Exit criteria:

We can index 1 million representative documents and measure search latency, relevance, memory, and index size.

### Phase 2 — PostgreSQL connector

Implement:

- Database connection.
- Schema discovery.
- Initial snapshot.
- Logical replication / CDC.
- Inserts, updates, and deletes.
- Checkpointing.
- Crash recovery.
- Index freshness metrics.

Exit criteria:

A PostgreSQL table can be indexed and searched while data continues to change, without losing acknowledged changes after recovery.

### Phase 3 — Search API and multi-tenancy

Implement:

- Search API.
- Field weighting.
- Filters.
- Tenant enforcement.
- Result highlighting.
- Query validation.
- API authentication.
- Integration tests.

Exit criteria:

A sample SaaS application can use the product for catalog search with verified tenant isolation.

### Phase 4 — Performance optimization

Investigate:

- Posting compression.
- Block-Max WAND.
- SIMD and bitmap operations.
- Segment merges.
- Cache behavior.
- Filter execution.
- Memory layout.
- Concurrent indexing and searching.

Exit criteria:

The system meets or improves on agreed benchmark targets under concurrent read/write workloads.

### Phase 5 — Developer experience and first deployment

Implement:

- CLI.
- Configuration files.
- Docker deployment.
- Health endpoints.
- Metrics and tracing.
- Index status.
- Rebuild and recovery commands.
- Documentation and example application.

The first deliverable should be usable by another developer without needing direct help from the project author.

### Phase 6 — Hosted control plane

Only after the data plane has demonstrated value:

- Organizations and projects.
- Database registration.
- Index management.
- Deployment provisioning.
- Usage metrics.
- Billing.
- Operational dashboard.

---

## 15. First demo to build

The first compelling demo should be a product catalog search application.

Dataset:
- 1 million products.
- 10 tenants.
- Multiple searchable fields.
- Product updates occurring continuously.

Search examples:

| Query | Expected behavior |
|---|---|
| `industrial pump` | Find products matching both terms |
| `stainless steel pump` | Rank products with strong matches across relevant fields |
| `PUMP-SS-002` | Prioritize exact SKU match |
| `stainles steel pum` | Demonstrate fuzzy matching in a later milestone |
| `"stainless steel"` | Match the exact phrase |
| `industrial OR hydraulic` | Demonstrate Boolean retrieval |

The demo should show:

1. Search relevance.
2. p50/p95/p99 latency.
3. Concurrent database writes.
4. Index freshness.
5. Tenant isolation.
6. Resource consumption.
7. Comparison with PostgreSQL FTS and at least one external search option.

The demo must make the product's advantage visible and measurable.

## 16. Risks and unresolved questions

| Risk | Why it matters | Investigation |
|---|---|---|
| Tantivy is sufficient already | Hard to differentiate by rebuilding it | Benchmark before custom implementation |
| PostgreSQL CDC complexity | Incorrect snapshots can lose or duplicate changes | Prove snapshot/replication correctness |
| Database resource overhead | Search indexing can affect production workloads | Measure CPU, I/O, WAL, and latency |
| External search consistency | CDC introduces freshness delays | Define and expose freshness contracts |
| Tenant isolation | A single leakage bug is critical | Adversarial isolation testing |
| Index merge overhead | Compaction can create latency spikes | Benchmark merge policies |
| Managed database restrictions | Native extensions may not be available | Test provider compatibility |
| Market differentiation | Existing products already offer strong search | Identify a narrow customer pain and measurable advantage |
| Operational complexity | A new search service can become another system to operate | Prioritize deployment and recovery simplicity |

## 17. Product success criteria

The product is not successful merely because it has an inverted index or supports BM25.

It should demonstrate:

1. Better search latency for a clearly defined workload.
2. Competitive or better relevance.
3. Lower total operational cost for the target customer.
4. Reliable synchronization with the source database.
5. Secure tenant isolation.
6. Straightforward integration.
7. Predictable behavior during indexing, updates, compaction, and recovery.

The most important product question is:

**Can a B2B SaaS company replace or avoid a separate search service for its relational application search workload and get a measurable improvement in cost, performance, or operational simplicity?**

That is what we need to prove.

---

# 18. Research references and TIN inspiration

These are the starting references for the engineering investigation. The agent should read the original material rather than relying only on this PRD.

## A. PlanetScale TIN — primary inspiration

**1. Introducing TIN**

https://planetscale.com/blog/introducing-tin

Study:
- Why TIN was built.
- Supported query types.
- CTID as a document identifier.
- Two-level bitmap representation.
- SIMD and POPCNT optimizations.
- Segment lifecycle.
- Merge behavior.
- Benchmark methodology.

**2. Anatomy of a Postgres Search Engine**

https://planetscale.com/blog/anatomy-of-a-postgres-search-engine

Study:
- Inverted indexes.
- Tokenization.
- Term dictionaries and postings.
- BM25.
- Top-K retrieval.
- Block-level score bounds.
- Segment architecture.
- Trade-offs in index design.

**3. PlanetScale Lead — source code**

https://github.com/planetscale/lead

Study:
- PostgreSQL extension structure.
- TIN-compatible SQL syntax.
- Index access method integration.
- Query parsing and operator behavior.
- PostgreSQL planner integration.
- How a search extension interacts with PostgreSQL.

Important: Lead is a development/testing implementation, not the production TIN indexing engine. Do not assume its implementation contains TIN's production retrieval algorithms.

**4. TIN product documentation / changelog**

https://planetscale.com/changelog/tin-text-search

Study supported behavior and compatibility claims. Verify current availability and deployment constraints independently.

## B. Existing search engines

**5. Tantivy — Rust search engine**

https://github.com/quickwit-oss/tantivy

Study:
- Index architecture.
- Inverted indexes.
- BM25 implementation.
- Tokenizers and token filters.
- Query parsing.
- Segment management.
- Compression.
- Fast fields.
- Incremental indexing.
- Merge policies.

**6. ParadeDB**

https://github.com/paradedb/paradedb

Study:
- PostgreSQL integration.
- Tantivy integration.
- BM25 index access method.
- Transaction and storage integration.
- Filtering and ranking.
- How it maps search-engine document identifiers to PostgreSQL rows.

**7. Apache Lucene**

https://lucene.apache.org/

Study:
- Mature inverted-index design.
- Query execution.
- Scoring.
- Segment management.
- Compression.
- Top-K retrieval.

## C. Database internals

**8. PostgreSQL index access methods**

https://www.postgresql.org/docs/current/indexam.html

Understand how a custom index type integrates with PostgreSQL.

**9. PostgreSQL GIN indexes**

https://www.postgresql.org/docs/current/gin.html

Understand the built-in inverted-index approach and its trade-offs.

**10. PostgreSQL full-text search**

https://www.postgresql.org/docs/current/textsearch.html

Understand tokenization, dictionaries, lexemes, query operators, and ranking.

**11. PostgreSQL logical replication**

https://www.postgresql.org/docs/current/logical-replication.html

Understand the source-data synchronization foundation.

**12. PostgreSQL MVCC**

https://www.postgresql.org/docs/current/mvcc.html

Understand transaction visibility and concurrent changes.

## D. Algorithms to investigate

- BM25 and BM25F.
- TF-IDF as a baseline comparison.
- Boolean retrieval.
- Positional indexes and phrase matching.
- Levenshtein and Damerau-Levenshtein distance.
- N-gram indexing.
- Trie and finite-state transducer autocomplete.
- WAND and Block-Max WAND.
- MaxScore.
- Posting-list compression and delta encoding.
- Roaring bitmaps and bitmap intersections.
- SIMD and CPU-native population counts.
- Reciprocal Rank Fusion for future hybrid search.

For each algorithm, explain:
1. What problem it solves.
2. How it works.
3. Its time and space trade-offs.
4. How existing search engines implement it.
5. Whether it is useful for our target workload.
6. How we will benchmark it.

---

# 19. Instructions for the engineering agent

The first agent session should not immediately start implementing the entire product.

Its job is to understand the product, inspect the references, validate the architecture, and turn the research into a concrete technical implementation plan.

### Required first-session tasks

1. Read this PRD fully.
2. Explore the TIN introduction and architecture article.
3. Inspect the Lead repository and distinguish its testing implementation from production TIN.
4. Explore Tantivy's source code and documentation.
5. Explore ParadeDB's PostgreSQL integration.
6. Study PostgreSQL GIN, logical replication, MVCC, and index access methods.
7. Compare the relevant search algorithms.
8. Identify which features can be reused from Tantivy and which require custom implementation.
9. Investigate the external data-plane architecture for managed PostgreSQL.
10. Propose a minimal Rust project structure.
11. Produce an architecture decision record (ADR) for the major technical choices.
12. Create a benchmark plan before making performance claims.

### Required research deliverables

Create:

```text
docs/
├── PRD.md
├── research/
│   ├── tin-architecture.md
│   ├── lead-codebase-analysis.md
│   ├── tantivy-analysis.md
│   ├── paradedb-analysis.md
│   ├── search-algorithms.md
│   ├── postgres-internals.md
│   └── competitive-analysis.md
├── architecture/
│   ├── system-overview.md
│   ├── indexing-pipeline.md
│   ├── query-execution.md
│   ├── tenant-isolation.md
│   └── adr/
└── benchmarks/
    ├── workload-definition.md
    ├── benchmark-methodology.md
    └── results/
```

### Important engineering rules

- Do not implement a custom search engine just for the sake of owning the algorithm.
- Do not copy TIN's PostgreSQL-specific CTID design into a portable abstraction.
- Do not make performance claims without reproducible benchmarks.
- Do not build the hosted control plane before the core search engine is useful.
- Do not introduce distributed infrastructure prematurely.
- Prefer small, measurable experiments over speculative architecture.
- Every major technical choice should have an ADR explaining alternatives and trade-offs.
- Keep the first version deployable locally through Docker.
- Make correctness, data consistency, and tenant isolation first-class requirements.

### First technical milestone

The first implementation milestone should be:

**A Rust-based search prototype that indexes one million representative product documents, supports multi-field BM25 search and structured filtering, and has a reproducible benchmark suite.**

Only after that works should we invest heavily in database synchronization and deployment infrastructure.

---

# Final product direction

We are not trying to build another Elasticsearch clone.

We are trying to build a search layer that understands relational application data, can keep itself synchronized with the database, and makes search performance and operational cost predictable.

TIN shows how much performance can be gained by understanding the underlying database rather than treating it as an arbitrary external data source.

Tantivy gives us a mature Rust search foundation. PostgreSQL provides the first integration target. Our opportunity is to combine these ideas into a developer-friendly, database-aware product that can eventually work across PostgreSQL, MySQL, and SQL Server.

**Build the smallest search system that can prove a meaningful advantage on a real application workload. Then expand it.**