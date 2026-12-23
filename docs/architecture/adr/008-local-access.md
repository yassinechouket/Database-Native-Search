# ADR 008 — Local search authorization

**M4.2 development scope.** One approved mapping, one process, synthetic data and trusted local users. The CLI remains an operator tool. The API has no administrative actions. The process needs local index access and a grants file, with no database credentials. The separate sync process owns PostgreSQL replication.

## Boundary

Only explicitly starting serve can open a listener. Bind IPv4 loopback, reject browser origins, allow no cross-origin access and never accept credentials via query strings. Use a disposable random credential for local development. Loopback HTTP provides no transport encryption. Do not proxy, forward ports, use real credentials or expose this service to other hosts. The [remote trust proposal](../tenant-isolation.md) still requires its own TLS and identity review.

A trusted operator provisions 32 random bytes encoded as 64 lowercase hex characters, separately per client. Keep raw tokens in private client storage and send one Authorization header using Bearer. The local JSON policy contains only the SHA-256 digest of the ASCII token, the index, tenant and expiry in Unix seconds. This format is for high-entropy random keys only. The policy and index directory must be operator-controlled. No password input, query logs, credential logs or raw backend errors.

## Request lifecycle

1. Reject absent, malformed or duplicated credentials. Validate all policy entries, reject duplicate digests, unknown tenants or mismatched mappings. Missing or invalid policy fails closed. No fallback grant or client-provided tenant.
2. Resolve a single numeric partition from the trusted mapping. Reject unknown fields and tenant overrides before opening a reader. Use only the mapping's configured return fields and filters. Product results use the existing fixed product projection.
3. Pin a published tenant reader. Check freshness, mapping identity and generation. Fail on a missing or inconsistent checkpoint. Share immutable readers only within the same generation, partition and local checkpoint.
4. Before release check current freshness, generation and the original grant again. Drop results if the grant disappeared, changed, expired or was disabled. The last check is the authorization decision point. Bytes already sent cannot be withdrawn.

## Operations and review

Replace the policy file atomically on the same filesystem. Rotate by adding a second distinct credential, switching clients, then removing the old one. Revoke by removal or disabling the entry. Never reissue a token to a different principal. Revocation requires no process restart. Remove all entries to deny all clients. An unreadable policy blocks access.

The data plane returns generic errors. Invalid requests receive 400, invalid or revoked credentials 401, wrong index 403, excessive bodies 413, saturation 429, unavailable policy or stale data 503 and timeouts 504. Health and readiness reveal only service state.

Credential revocation and PostgreSQL row visibility have separate boundaries. A source change can remain invisible until sync. Ownership changes must be prohibited at source. The local demo provides no immediate row-level revocation, per-tenant resource quotas or remote authentication. Retain the CLI rollback path and obtain independent human review before deployment.

Review references include the [OWASP authorization checklist](https://cheatsheetseries.owasp.org/cheatsheets/Authorization_Cheat_Sheet.html) and [RFC 6750 transport requirements](https://www.rfc-editor.org/rfc/rfc6750#section-5). The local synthetic harness does not implement an OAuth service.
