# How to rebuild "Database-Native Search" from scratch

A step-by-step roadmap for copying this project yourself. It follows the order the original author built it in, so every step gives you something that runs.

> This guide is based on reading the repository's README, PRD, architecture docs, `AGENTS.md`, `Cargo.toml` files and the entry points of the code. I did not build or run the project while writing it. Command names and limits come from the repo's own docs. Verify versions on your machine.

---

## Part 1 — What is this project? (the easy version)

### The problem

Your app stores data in **PostgreSQL** (products, customers, articles). Users type `industrial stainless steel pump` and expect the best matches first, in a few milliseconds.

- SQL `LIKE '%pump%'` is slow on big tables and has no real "best match" ranking.
- The usual fix is to add Elasticsearch or OpenSearch. Then you must run another cluster, keep two copies of the data in sync, and worry about one customer seeing another customer's data.

### The idea

Build a **small search service that sits next to PostgreSQL** and keeps its own search index in sync automatically:

```text
 PostgreSQL (source of truth)
     │  1. one-time copy of existing rows ("snapshot")
     │  2. then a live stream of changes (logical replication / WAL)
     ▼
 searchd  ──►  search index on disk (Tantivy), one index per tenant
     ▲
     │  3. app asks: "industrial pump", filters, limit 20
 HTTP API / CLI  ──►  ranked results in about 1–10 ms
```

PostgreSQL stays the **only source of truth**. The index is a disposable copy that can always be rebuilt.

### What it does, in plain words

| Piece | What it means |
|---|---|
| **Snapshot + CDC** | Copy all current rows once, then follow every insert, update and delete from PostgreSQL's change log (WAL) so the index stays fresh. Nothing is lost between the copy and the stream. |
| **Tantivy** | An existing Rust search library (like Lucene). It does the inverted index and BM25 ranking. The project does **not** write its own search engine. |
| **BM25 ranking** | Scores a result higher when it contains rare query words, repeats them, and is short. |
| **Filters** | `available = true`, `price between 10 and 500`, `category in [...]`. Applied together with the text query. |
| **Boolean queries** | `industrial AND pump`, `(industrial OR hydraulic) AND NOT valve`. |
| **Multi-tenancy** | Each customer ("tenant") gets its own separate index directory. Scores and word statistics are never shared, so one tenant's data cannot change or leak into another's results. |
| **Safety rules** | The index is only published after it is durably saved. PostgreSQL is only told "I'm done with changes up to here" after that. If sync breaks, searches stop instead of returning stale data. |
| **HTTP API** | Local-only server with per-tenant bearer tokens ("grants"). The token's tenant decides what you can see, never something the client sends. |
| **Benchmarks** | Reproducible scripts that measure latency and check correctness on 1 million fake products. |

### What it is not

This is a **research prototype / first experiment**, not a finished product. The project's own docs say so: it runs on loopback only, supports PostgreSQL 17 only, max 10 tenants per mapping, no TLS, no typo tolerance, no phrase search, and no claim of being faster than competitors. It is mainly an answer to one question:

> Can a company avoid a separate search cluster and still get fast, correct, tenant-safe search over its Postgres data?

### Measured results the repo reports (single Windows machine, synthetic data)

- 1M products, 10 tenants: p95 about 6–7 ms at 1,000 reads/s plus 100 writes/s (`docs/benchmarks/results/milestone-2.md`).
- Warm filtered query on one 100k-doc tenant: p50 about 1 ms.
- The docs stress that these are local diagnostics, not production claims.

---

## Part 2 — How the code is organized

A Rust workspace, about 4,000 lines of Rust, plus Python test fixtures:

```text
Cargo.toml                  workspace (edition 2024, Rust >= 1.88)
crates/catalog/             the "language": Product type, request/filters, the AND/OR/NOT query parser
crates/search/              Tantivy wrapper: build index, per-tenant writers, BM25 search, stored fields
crates/postgres/            PostgreSQL side: libpq FFI (pq.rs, the only unsafe code),
                            pgoutput decoder (wire.rs), YAML config + table mapping (mapping.rs)
bins/searchd/               the program you run: inspect | index | rebuild | sync | status | search | verify | serve
tools/bench/                standalone benchmark on a JSONL file (build / search / count / measure)
examples/*.yaml             sample mappings: products, customers, articles
docs/                       PRD, ADRs (decisions), research notes, benchmark scripts, Postgres fixtures
tools/check.py              one command that runs fmt, lint, tests (and optionally the Postgres demo)
```

Dependency direction (keep it one-way):

```text
catalog  ◄── search ◄── bench
   ▲            ▲
   └── postgres │
         ▲      │
         └── searchd
```

Rules from `AGENTS.md` worth copying: `catalog` owns the query model; `search` owns Tantivy; `postgres` owns COPY/pgoutput/libpq; `searchd` owns workflow and recovery; `bench` is never a dependency of production code.

---

## Part 3 — What to install first

| Tool | Why | Notes |
|---|---|---|
| Rust stable >= 1.88 (rustfmt + clippy) | whole project | the repo was reviewed with 1.96.1 |
| A platform linker | Rust builds | Windows: Visual Studio Build Tools (C++ workload) |
| PostgreSQL 17 + libpq dev files | CDC connector | the exported-snapshot flow targets PG17. On Windows set `PQ_LIB_DIR` to `C:\Program Files\PostgreSQL\17\lib` |
| Python 3 | fixtures, data generator | repo used CPython 3.14.0 |
| Ruff | Python lint | `pip install ruff` |
| Git | version control | |

Check: `cargo --version`, `psql --version`, `python --version`.

---

## Part 4 — The roadmap

Each phase ends with a **"done when"** test. Do not start the next phase until it passes. This is the single most important habit of the original project.

### Phase 0 — Understand before coding (about 1–2 days)

Read, in this order:
1. `docs/PRD.md` sections 1–3 (goal) and 9–10 (sync + security).
2. `docs/architecture/system-overview.md` and the ADRs 001–008.
3. Skim `docs/research/` (Tantivy, TIN, ParadeDB, GIN). You only need the ideas: inverted index, BM25, why an external index needs its own copy of the data.

Write a one-page note answering: *what is my data, who are my tenants, what do users search for?*
**Done when** you can explain the diagram in Part 1 without looking at it.

---

### Phase 1 — Project skeleton (about 1 hour)

```powershell
cargo new --lib crates/catalog
cargo new --lib crates/search
cargo new --bin tools/bench
```

Create the root `Cargo.toml`:

```toml
[workspace]
members = ["crates/catalog", "crates/search", "tools/bench"]
resolver = "3"

[workspace.package]
edition = "2024"
rust-version = "1.88"

[workspace.dependencies]
anyhow = "1"
serde = { version = "1", features = ["derive"] }
serde_json = "1"

[workspace.lints.rust]
unsafe_code = "deny"
```

Add `tantivy = { version = "=0.27.0", default-features = false, features = ["mmap", "lz4-compression"] }` to `crates/search`. The author pins exact versions and commits `Cargo.lock`; do the same and build with `--locked`.

**Done when** `cargo build --workspace` succeeds.

---

### Phase 2 — The query language: `crates/catalog` (about 1 day)

Build the data model and parser. No search yet.

1. `Product { id, tenant_id, name, brand, category, description, sku, price_cents, available, listed }` with `#[serde(deny_unknown_fields)]` so bad input fails loudly.
2. `Request { query, filters, limit }`. Filters: `available: bool`, `category: [string]`, `price_cents: {gte, lt}`. `limit` defaults to 20, allowed 1–100.
3. A small parser producing `Expr::{Word, Sku, And, Or, Except}`:
   - adjacent words mean AND
   - uppercase `AND`, `OR`, `AND NOT`, parentheses
   - precedence: `AND` / `AND NOT` bind tighter than `OR`
   - a term containing `-` (like `PUMP-SS-002`) is an exact SKU
4. Hard limits (this is a security habit, not a nicety): query max 512 bytes, max 32 words, nesting depth 4, word length < 40, price range must be non-empty.

Write the unit tests first, for example `industrial pump`, `(industrial OR hydraulic) AND NOT valve`, `PUMP-SS-002`, `a OR b AND c`, unclosed parenthesis, empty query, limit 0, limit 101.

**Done when** all those tests pass and bad input returns an error, not a panic. The repo also forbids `unwrap`/`expect` in non-test code, so use `?` and `ensure!`.

---

### Phase 3 — The index: `crates/search` (about 3–5 days)

Turn `Expr` + filters into a Tantivy query.

1. **Schema.** Text fields `name`, `description`, `category`, `brand` (tokenized, BM25). Exact fields for `sku`, `tenant`, `id`. Fast fields for `price_cents`, `available`, `category` filtering. Store only what you return (`id`, `tenant`, `name`, `sku`).
2. **One index per tenant**, in numeric directories `0..9`. Never build paths from request strings. A tenant value only selects a configured number.
3. **Writing.** One writer per populated tenant with a 32 MB budget. Reject duplicate `(tenant, id)` keys while importing. Commit in batches.
4. **Searching.**
   - Word -> match on all four text fields and add the scores (multi-field BM25).
   - Sku -> exact term query on the SKU field.
   - And / Or / Except -> Tantivy boolean queries (`Must`, `Should`, `MustNot`).
   - Filters -> `Must` clauses with zero score contribution.
   - Always add the tenant predicate yourself, then **re-check every returned document's tenant**.
5. Return `id, name, sku, score`.

Integration tests (`crates/search/tests/catalog.rs` in the repo is the model):
- Two tenants with the same product id. Searching tenant A never returns B's row.
- Adding unrelated documents to tenant B does **not** change tenant A's scores. The author found a shared index changed one score from 0.288 to 1.540, which is why indexes are per-tenant.
- Filters change results correctly (price range is `gte` inclusive, `lt` exclusive).
- Reopening the index returns the same results.

**Done when** the tests pass and results match a brute-force check ("score every doc, take the top K") on a small corpus.

---

### Phase 4 — Fake data and a benchmark CLI: `tools/bench` (about 2–3 days)

1. Write `docs/benchmarks/catalog.py`: a seeded generator (`--rows 1000000 --seed 42`) producing JSONL products with realistic names, SKUs like `PUMP-SS-002`, brands, categories, prices, 10 tenants. Seeded means reproducible.
2. Write `bench` with four commands:
   - `bench build <jsonl> <dir>` — stream the file with a reused line buffer, index it, write a `READY` marker. Refuse to overwrite an existing directory.
   - `bench search <dir> <tenant> '<json request>'`
   - `bench count <dir> <tenant> '<query json>'`
   - `bench measure <dir> <rounds>` — checks reference counts first, then warms up, then measures p50/p95/p99.
3. Rule from the repo: **a speed number is only valid if the correctness check passed in the same run.**

Commands to reproduce (PowerShell):

```powershell
cargo test --release --locked --workspace --exclude searchd --exclude catalog-postgres
cargo build --release --locked -p bench
python docs/benchmarks/catalog.py "$env:TEMP/catalog-1m.jsonl" --rows 1000000 --seed 42
./target/release/bench.exe build "$env:TEMP/catalog-1m.jsonl" data
./target/release/bench.exe search data 0 '{"query":"industrial pump","filters":{"available":true},"limit":3}'
./target/release/bench.exe measure data 200
```

**Done when** 1M products index successfully and the five reference counts match an independent source (a plain scan in Python).

This is the repo's "Milestone 1/2". **Stop here and decide whether it is useful on its own.** It already is a working standalone search engine.

---

### Phase 5 — Load testing and honest benchmarks (about 3–5 days)

Copy the approach in `docs/benchmarks/`:

- Replay seeded requests at a fixed arrival rate (500, 1,000 reads/s), with and without concurrent writes (100 to 1,000 writes/s).
- Record p50, p95, p99, errors, peak RAM, CPU, index size.
- Try the "ten per-tenant indexes vs one shared index with a filter" comparison.
- Write down what you did **not** measure (network, crash recovery, competitors).

**Done when** a results file exists with exact commands, hardware and caveats.

---

### Phase 6 — PostgreSQL connector: `crates/postgres` (about 2–4 weeks, the hardest part)

Add `crates/postgres` and `bins/searchd` to the workspace. Dependencies: `pq-sys = "=0.7.10"`, `serde_yaml_ng`, `uuid`, `fs4`, `sha2`, `tempfile`.

Build it in these small steps, testing each against a real PostgreSQL 17 (a disposable cluster, never real data):

1. **Config.** YAML like `examples/products.yaml`: connection env var, schema, table, publication, primary key, index directory, searchable fields, filters, tenant field.
2. **libpq wrapper (`pq.rs`).** All `unsafe` lives in this one file. Every `unsafe` block needs a `// SAFETY:` comment (the workspace denies undocumented unsafe blocks). Alternative if FFI scares you: first prototype with the pure-Rust `tokio-postgres` for the snapshot, but logical replication streaming is easier through libpq as the repo does.
3. **`inspect`.** Connect, print the source identity (system id, timeline, database, relation oid, column signature). Store it later to detect "this is a different database now".
4. **Snapshot (`index` command).**
   - Create a logical replication slot and **export its snapshot**.
   - `COPY` all rows using that snapshot into a **new hidden generation** directory.
   - Because the slot and snapshot match, no change can fall between the copy and the stream. This is the core of ADR 005.
   - Write a manifest `current.json` atomically (temp file, fsync, rename) only when the generation is complete.
5. **Stream decoder (`wire.rs`).** Parse `pgoutput` messages: Begin, Relation, Insert, Update, Delete, Commit, plus logical messages used as heartbeats. Handle TOAST unchanged columns.
6. **`sync` loop.**
   - Apply only **committed** transactions, in order.
   - Update/delete by the full primary key (including tenant).
   - Commit every tenant partition first, then publish the manifest, then send feedback to PostgreSQL. **Never acknowledge WAL beyond what you published.**
   - Emit a heartbeat about every 250 ms. Searches refuse when the heartbeat is 5 s or older.
   - On any known failure: expire the manifest heartbeat and exit instead of serving stale data.
7. **`status`, `rebuild`, `search`.** `status` prints document count, segments, LSNs, retained WAL, freshness. `rebuild` makes a new generation with the same config.
8. **`verify`.** Compare every stored row by key against SQL. A total count alone is not proof of correctness (a finding in `docs/foundation.md`).
9. **Locking.** `writer.lock` (exclusive) so only one writer runs, `publish.lock` (shared for readers).

Test drills (the repo's `docs/postgres/*.py` scripts are the blueprint): insert, update, delete, rollback, restart in the middle of a batch, kill the process, change a row's tenant (must be rejected), duplicate ids across tenants.

**Done when** you can change rows in PostgreSQL while `sync` runs, searches see the changes within a second, and after a kill-and-restart `verify` shows zero missing, duplicate or stale rows.

Common traps the original docs call out:
- A replication slot that nobody reads keeps WAL forever and can fill the disk. Monitor `retained_wal_bytes`.
- Never advance or drop an ambiguous slot just to get past an error.
- Do not run `cargo clean` while the test cluster stores its data under `target`.

---

### Phase 7 — Configurable tables and multi-tenant mapping (about 1 week)

Generalize beyond the products table (the repo's "M4.1"):

1. Let the YAML declare `columns` (name + type, all NOT NULL, in physical order), `primary_key` (must include the tenant column), `tenants: [...]` (1–10 values), `searchable`, `filters`, `returned`.
2. Supported types: text, varchar, int2/4/8, boolean, float4/8, uuid, date, timestamp, timestamptz.
3. All searchable fields feed one combined text field; filters are exact equality on configured fields.
4. Reject unknown tenants, schema drift and ownership changes instead of guessing.
5. Tests on three schemas (see `examples/products.yaml`, `customers.yaml`, `articles.yaml`).

**Done when** the same binary indexes and searches three different tables correctly, including equal ids in different tenants.

---

### Phase 8 — Authenticated HTTP API (about 1 week)

The `serve` command (the repo's "M4.2"). Add `axum` (minimal features) and `tokio`.

1. Bind **127.0.0.1 only**.
2. `GET /health`, `GET /ready`, `POST /v1/indexes/{name}/search`.
3. Auth via `Authorization: Bearer <token>`. The grants file stores **only the SHA-256 digest** of each token, plus index, tenant and expiry time. Compare digests in constant time (`subtle`).
4. Tenant comes from the grant only, never from the request body or URL.
5. Limits: 16 concurrent operations, 16 KiB request body, 64 KiB grants file, 2 s handler timeout. Unsupported content type returns 415.
6. Revocation: atomically replace the grants file (write a sibling, rename it over).
7. Never log tokens, SQL or document text.

**Done when** two tokens for two tenants each see only their own rows, an expired or revoked token gets rejected, and a request with a spoofed tenant field is ignored.

---

### Phase 9 — Quality gate and docs (about 2–3 days)

1. `tools/check.py`: runs `cargo fmt --check`, `ruff`, Python unit tests, `cargo clippy -D warnings`, `cargo test --locked`, and with `--postgres` the disposable demo.
2. Write ADRs (short decision records: context, decision, alternatives, consequences) for: external deployment, Tantivy vs custom engine, identity and isolation, retrieval, bootstrap, recovery, local access.
3. Write a "known gaps" list. The original has: no TLS, crash and power-loss recovery under-tested, 10-tenant bound, no competitor comparison.

**Done when** another person can clone, run one command, and get a green check plus a working demo.

---

### Phase 10 — Later ideas (only if Phases 1–9 prove value)

In the PRD's priority order: phrase queries, bounded typo tolerance, autocomplete, highlighting, relevance tuning with labelled queries, optimized top-K (Block-Max WAND is already inside Tantivy), then competitor benchmarks (PostgreSQL GIN, ParadeDB, OpenSearch), then TLS, quotas, Docker, and a hosted control plane. The PRD is explicit: do not build the hosted control plane before the core is useful.

---

## Part 5 — Suggested order if you have limited time

| Goal | Do these phases | Result |
|---|---|---|
| "Understand and demo search quickly" | 1, 2, 3, 4 | Standalone fast search over a JSONL file. No database. |
| "Real database integration" | 1–4, then 6 | Live-synced Postgres search CLI |
| "Full copy" | 1–9 | Everything the repo does |

A good first success target: **Phases 1–4 in about two weeks.** Phase 6 is a project of its own, so do not underestimate it.

---

## Part 6 — Habits to copy from this repo

1. **Write the invariant and a failing test first**, then the fix.
2. **PostgreSQL is the truth.** Anything in the index can be rebuilt.
3. **Scope first, verify after.** Filter by tenant before retrieval, then re-check each result.
4. **Fail closed.** On a sync error, stop serving instead of serving stale data.
5. **Never acknowledge what you have not made durable.**
6. **No performance claim without correctness checks and reproducible commands.** Report observed numbers separately from targets.
7. **Small dependencies, pinned versions, `--locked` builds.**
8. **Keep unsafe code in one file, with a written reason for each block.**
9. **Keep experimental code (`bench`) out of production dependencies.**

---

## Part 7 — Quick command cheat sheet (from the repo docs)

```powershell
# local checks (no database writes)
python -B tools/check.py

# plus the disposable Postgres demo on port 55438
python -B tools/check.py --offline --postgres

# warm latency diagnostic
python -B tools/check.py --offline --bench

# searchd workflow (after the fixture/cluster is up)
$d = './target/release/searchd.exe'; $c = 'examples/products.yaml'
& $d inspect --config $c
& $d index   --config $c
& $d sync    --config $c           # continuous; add --once for one pass
& $d status  --config $c
& $d search  --config $c products --tenant 0 'industrial pump'
& $d verify  --config $c           # needs a quiet source and no running sync
& $d rebuild --config $c
& $d serve   --config examples/customers.yaml --grants target/mapped-lab/grants.json --port 7700
```

**Safety:** the fixture scripts delete and recreate synthetic rows and terminate replication sessions. Run them only against the throwaway clusters they create (ports 55437, 55438, 55439). Never point them at real data.
