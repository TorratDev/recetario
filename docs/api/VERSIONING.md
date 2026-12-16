# API Versioning & Compatibility Policy

## Current state

The JSON API is served under `/api/v1` via Axum's `Router::nest("/api/v1", api_v1)` in `crates/server/src/lib.rs`, with shared request/response DTOs in `crates/core` (`recetario-core`) and unified error serialization via `AppError` → `ApiErrorBody { code, message, details }`. No generated OpenAPI spec file exists in the repository yet.

## Versioning scheme

**Path-based versioning**: the current contract lives at `/api/v1/...`. When a breaking change is required, introduce `/api/v2/...` mounted alongside `/api/v1` in `crates/server/src/lib.rs` so existing clients (`recetario-web`, `recetario-desktop`, `mobile/`) can migrate without immediate breakage.

Rejected alternatives:
- **Header/media-type versioning** (`Accept: application/vnd.recetario.v2+json`) — harder to test with curl and clients, no material benefit over path versioning at this scale.
- **Query-param versioning** (`?version=2`) — easy to omit by accident, weaker as a contract.

## Compatibility rule

Within a major version (`/api/v1`, then `/api/v2`, ...), only **additive, backward-compatible** changes are allowed:
- New optional request fields (with `#[serde(default)]` where needed), new response fields, new endpoints, new query parameters.
- Loosening a validation rule (e.g. allowing a previously-rejected value).

Anything else — removing/renaming a field, changing a field's type or semantics, tightening validation, changing a status code for an existing case, changing the meaning of an error `code` — requires a new major version.

## Deprecation process

1. Document the deprecation in `docs/api/CHANGELOG.md` with the replacement endpoint and planned sunset date.
2. Emit `Deprecation: true` and `Sunset: <date>` response headers on the deprecated endpoint for at least one full release cycle before removal.
3. Only remove the deprecated version/endpoint after its `Sunset` date has passed.

## Breaking-change checklist (use before merging any API change)

- [ ] Does this remove or rename a response field, or change its type?
- [ ] Does this change an existing status code for a case that previously returned a different one?
- [ ] Does this tighten request validation (a previously-accepted request would now be rejected)?
- [ ] Does this change the meaning of an existing `code` value in `ApiErrorBody`?
- [ ] Does this change default behavior for an existing endpoint (e.g. default sort order, default pagination size)?

If any box is checked: this is a breaking change — it goes in the next major version (`/api/v2`), not `/api/v1`, and must be recorded in `docs/api/CHANGELOG.md`.

## Governance

Any PR modifying `/api/v1` DTOs in `crates/core` or route contracts in `crates/server/src/routes/` should also update `docs/api/CHANGELOG.md` and be reviewed against this checklist before merge.
