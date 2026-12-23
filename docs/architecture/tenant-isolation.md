# Tenant isolation and stale access

**Proposed trust boundary.** One customer deployment, one database, ten tenant directories. Every currently authorized catalog reader can see all projected products of its tenant. This trial excludes row-level ACLs, confidential deletions requiring immediate disappearance and ownership transfers. Asynchronous replication cannot enforce an immediate revocation.

## Enforce before retrieval

* Authenticate each request over private TLS using a customer-issued client certificate mapped server-side to a single project, index and tenant. Check current grants on every request, including reused connections. Reject missing, expired, revoked or ambiguous identities and client tenant overrides. Recheck grant version before release. Rotate certificates with a limited overlap and close revoked connections. Fail closed when authorization state is unavailable.
* Give query code only a scoped reader. Directory names come from a trusted registry. Verify generation, mapping and tenant when opening, writing and returning results. Reject null and unknown tenants. Database constraints and write permissions must prevent tenant changes and cross-tenant identity reuse. Detection in CDC is too late to prevent a stale read.
* Require the same scope for hits, counts, facets, snippets, debugging and suggestions. Disable unused endpoints and result caches. Future cache keys include project, tenant, index generation, visible version, policy epoch and canonical request. Do not expose raw WAL positions, global scores, term lists or per-tenant operational metrics to clients.
* Protect indexes, backups, temporary files and credentials with encrypted storage, restricted service identities and secret references. Separate administration from querying. Audit grants, configuration, rebuild, slot retirement and rotation without logging row bodies or queries. Bound CPU, disk and concurrency per tenant. Shared process timing and privileged operator access remain residual risks.

## Source and revocation

Use a DBA-created publication, dedicated replication login and narrowly scoped snapshot SELECT, with separate heartbeat write permissions. Restrict outbound network and verify server identity. [PostgreSQL publication privileges](https://www.postgresql.org/docs/17/logical-replication-security.html) do not isolate publications from a replication role. Treat that role as highly privileged. Reject mismatched snapshot and stream visibility. Rotate by reconnecting at verified durable progress. No assumption that SQL RLS follows rows into search.

Ordinary deletes disappear at reader publication. Retire old searchers promptly. Compaction and backup expiration determine physical erasure. For sensitive changes deny access synchronously before source mutation, drain prior requests and reopen only after a verified barrier. If this cannot be coordinated, require authoritative per-request checks with candidate refill and protected aggregates, or keep those workloads in PostgreSQL.

## Adversarial acceptance tests

Seed two tenants with the same local IDs and different canary text. Include a case where all globally highest matches belong to the other tenant. Compare to an independent scoped scan for nested OR, exclusion, empty and malformed filters, forged scope, repeated keys, cache reuse, stale readers and concurrent rotations. Exercise mixed-tenant transactions, wrong-directory restoration, interrupted rebuilds, delete lag and attempts to change ownership. Inspect hits, errors, metadata, logs, suggestions and counts. Any foreign content, inference through global ranking statistics, or authorization failure returning data blocks release.

Separate directories isolate statistics and dictionaries at the cost of writers, small segments and more complex commits. A shared index with mandatory filters reduces writer count but couples IDF and increases bypass risk. Grouping small tenants into buckets retains those issues within each group. Separate processes and storage keys are the next option when resource or administrator isolation matters.
