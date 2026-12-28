# Route role matrix

**What this is:** every route the router registers, with the role it
requires and whether it is subject to CSRF. Generated from
`src/routes/*.rs` and verified by hand.

**Complete since v1.33.0** (#835): `tests/route_role_matrix.rs` compares
the method + path pairs with the router, both ways. It does not check the
roles: those are read from the handlers by hand.

**How the roles below were established:** each row's role is the
`Session::require_role` / `require_role_with_return` call at the top of
its handler, or the `ApiKeyAuth` / `ApiKeyWrite` extractor in its
signature. A row reading **Anonymous** means the handler asks for
nothing: the public catalogue and the wish list.

**Keeping it honest:** a new route means a new row, in the PR that adds
it; the test above fails otherwise.

## CSRF exemption

Every state-changing method (POST / PUT / PATCH / DELETE) on every route in
this matrix requires a matching `X-CSRF-Token` header or `_csrf_token` form
field — see `src/middleware/csrf.rs`. The sole exempt route is:

| method | path | rationale |
|---|---|---|
| POST | `/login` | No authenticated session exists at request time. `SameSite=Lax` on the session cookie is the login-CSRF mitigation (a cross-site top-level POST does not carry the cookie). |

Frozen by `src/templates_audit.rs::csrf_exempt_routes_frozen` — adding a new
exempt route requires a visible edit to `CSRF_EXEMPT_ROUTES` in
`src/middleware/csrf.rs` AND an update to the audit assertion in the same PR.

## Role model

- `Anonymous` — no `session` cookie (or invalid/expired).
- `Librarian` — authenticated user with role `librarian`.
- `Admin` — authenticated user with role `admin` (Guy).

Ordering: `Anonymous < Librarian < Admin`. A route requiring `Librarian` is also accessible to `Admin` (enforced by `Session::require_role`, `src/middleware/auth.rs`).

## Standing policy decisions

1. **Location mutations → Librarian**, except `DELETE /locations/{id}` which remains **Admin**. Rationale: daily cataloging (scan → shelve → occasionally create a new location) must not require Guy's intervention. Destructive removal of a location impacts taxonomy structure and loan/volume references, so deletion stays Admin.
2. **Borrower mutations → Librarian**, except `DELETE /borrower/{id}` which remains **Admin**. Rationale: consistent with `POST /borrowers` (already Librarian). Destructive removal of personal data (soft-delete but cascades loan deactivation) stays Admin.
3. **Anonymous reach** covers catalog browsing, detail pages and the wish list (household sharing) only. All loan/borrower surfaces — including list pages — stay Librarian (Epic 7 scope: "anonymous visibility excludes loan-related data").
4. **`GET /catalog`** is Anonymous — the primary entry for visitors.
5. **`GET /locations`** (tree browser) is Anonymous, like the rest of the browse surface.

## Matrix

Columns: `method | path | role | csrf | note`. `csrf` is `—` for GET (the middleware only guards state-changing methods), `no` for every mutating route — meaning a token is required — and **yes** only for the single exempt route, `POST /login`.

### Root and infrastructure

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/health` | Anonymous | — | Liveness probe. Whitelisted by the setup gate so an orchestrator can reach it before the wizard runs. |

### Admin shell, Health tab and Trash (`src/routes/admin.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/admin` | Admin | — | Six-tab shell; Librarian → 403, Anonymous → 303 /login. |
| GET | `/admin/health` | Admin | — | Health panel fragment (HTMX + direct). |
| POST | `/admin/health/bulk-cover-refetch` | Admin | no | Long-running background action; paced and back-off'd (#419). |
| POST | `/admin/health/bulk-metadata-backfill` | Admin | no | Long-running background action over already-cataloged titles (#389). |
| GET | `/admin/trash` | Admin | — | List soft-deleted items; filter by type, search by name; paginated (25/page). |
| GET | `/admin/trash/{table}/{id}/permanent-delete` | Admin | — | Show confirmation modal with friction (type name to enable button). |
| POST | `/admin/trash/{table}/{id}/permanent-delete` | Admin | no | Hard-delete soft-deleted item; create audit entry; return feedback + OOB swap. |
| POST | `/admin/trash/{table}/{id}/restore` | Admin | no | Clear `deleted_at`, bump `version`. POST, not GET, so it rides the CSRF layer (#478). Returns the conflict modal first when restoring would clash with a newer relationship. |

### Admin → API keys (CR #241) (`src/routes/admin_api_keys.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/admin/api-keys` | Admin | — |  |
| POST | `/admin/api-keys` | Admin | no |  |
| DELETE | `/admin/api-keys/{id}` | Admin | no |  |
| GET | `/admin/api-keys/{id}/delete-modal` | Admin | — |  |
| POST | `/admin/api-keys/{id}/revoke` | Admin | no |  |
| GET | `/admin/api-keys/{id}/revoke-modal` | Admin | — |  |

### Admin → Reference data → Labels (#443) (`src/routes/admin_labels.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/admin/reference-data/labels` | Admin | — |  |
| POST | `/admin/reference-data/labels` | Admin | no |  |
| POST | `/admin/reference-data/labels/{id}/delete` | Admin | no |  |
| GET | `/admin/reference-data/labels/{id}/delete-modal` | Admin | — |  |
| POST | `/admin/reference-data/labels/{id}/rename` | Admin | no |  |

### Admin → Reference data (`src/routes/admin_reference_data.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/admin/reference-data` | Admin | — | Reference Data panel (4 sub-sections). |
| GET | `/admin/reference-data/contributor-roles` | Admin | — | Contributor roles section list fragment. |
| POST | `/admin/reference-data/contributor-roles` | Admin | no | Create role (reactivates on collision). |
| POST | `/admin/reference-data/contributor-roles/{id}/delete` | Admin | no | Soft-delete role with usage guard. |
| GET | `/admin/reference-data/contributor-roles/{id}/delete-modal` | Admin | — | Delete-confirm modal fragment. |
| POST | `/admin/reference-data/contributor-roles/{id}/rename` | Admin | no | Rename role with optimistic locking. |
| GET | `/admin/reference-data/genres` | Admin | — | Genres section list fragment. |
| POST | `/admin/reference-data/genres` | Admin | no | Create genre (reactivates soft-deleted on name match). |
| POST | `/admin/reference-data/genres/{id}/delete` | Admin | no | Soft-delete; refused with 409 if `count_usage > 0`. |
| GET | `/admin/reference-data/genres/{id}/delete-modal` | Admin | — | Delete-confirm modal fragment. |
| POST | `/admin/reference-data/genres/{id}/rename` | Admin | no | Rename with optimistic locking. |
| GET | `/admin/reference-data/node-types` | Admin | — | Location node types section list fragment. |
| POST | `/admin/reference-data/node-types` | Admin | no | Create node type. |
| POST | `/admin/reference-data/node-types/{id}/delete` | Admin | no | Soft-delete node type; usage guard matches by name. |
| GET | `/admin/reference-data/node-types/{id}/delete-modal` | Admin | — | Delete-confirm modal fragment. |
| POST | `/admin/reference-data/node-types/{id}/rename` | Admin | no | Transactional rename — cascades to `storage_locations.node_type` (loose VARCHAR FK). |
| GET | `/admin/reference-data/volume-states` | Admin | — | Volume states section list fragment. |
| POST | `/admin/reference-data/volume-states` | Admin | no | Create volume state with `is_loanable` flag. |
| POST | `/admin/reference-data/volume-states/{id}/delete` | Admin | no | Soft-delete with usage guard. |
| GET | `/admin/reference-data/volume-states/{id}/delete-modal` | Admin | — | Delete-confirm modal fragment. |
| POST | `/admin/reference-data/volume-states/{id}/loanable` | Admin | no | Toggle `is_loanable`; surfaces warning modal if active loans exist. |
| POST | `/admin/reference-data/volume-states/{id}/loanable/confirm` | Admin | no | Apply loanable toggle force=true (forward-only). |
| POST | `/admin/reference-data/volume-states/{id}/rename` | Admin | no | Rename with optimistic locking. |
| GET | `/admin/reference-data/volume-states/{id}/row` | Admin | — | Re-render row partial — used by Cancel-on-warning to revert checkbox visual state. |
| POST | `/admin/reference-data/genres/{id}/make-default` | Admin | no | Default genre of new titles. |

### Admin → System settings (`src/routes/admin_system.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/admin/system` | Admin | — | System settings panel (3 forms: Loans, Providers, Language). |
| POST | `/admin/system/language` | Admin | no | Save default language; reloads cache; takes effect on the next fresh anonymous visitor and the next new title without a language. |
| POST | `/admin/system/loans` | Admin | no | Save overdue threshold; reloads `AppSettings` cache. |
| POST | `/admin/system/log-level` | Admin | no |  |
| POST | `/admin/system/proposals` | Admin | no | 11-15 — resubmission delay for rejected proposals (days, 0..=3650) |
| POST | `/admin/system/purchase-thresholds` | Admin | no | 16-3 — from when an agent may propose replacing a purchase price (negligible amount, gap factor 2..=100) |
| POST | `/admin/system/provider-timeouts` | Admin | no |  |
| POST | `/admin/system/providers` | Admin | no | Save 3 provider API keys (Google Books / OMDb / TMDb) in one transaction; NoChange/Clear/Set state machine; reloads cache. |
| POST | `/admin/system/sessions` | Admin | no |  |
| POST | `/admin/system/timeouts` | Admin | no |  |
| POST | `/admin/system/valuation` | Admin | no |  |
| POST | `/admin/system/backups` | Admin | no | 19-7 — automatic backups: interval and number kept. |
| POST | `/admin/system/time-zone` | Admin | no | Time zone of the displayed dates. |

### Admin → Users (`src/routes/admin_users.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/admin/users` | Admin | — | List + form container (story 8-3 implements). |
| POST | `/admin/users` | Admin | no | Create user; validates; hashes password Argon2. |
| GET | `/admin/users/new` | Admin | — | Create user form fragment (HTMX). |
| POST | `/admin/users/{id}` | Admin | no | Update user (role, username, optional password). |
| POST | `/admin/users/{id}/deactivate` | Admin | no | Soft-delete user + invalidate sessions (atomic tx). |
| GET | `/admin/users/{id}/deactivate-modal` | Admin | — |  |
| GET | `/admin/users/{id}/edit` | Admin | — | Edit user form fragment (HTMX, pre-filled). |
| POST | `/admin/users/{id}/reactivate` | Admin | no | Clear `deleted_at`; user can log in again. |

### Admin → Backups (`src/routes/admin_backups.rs`, `src/routes/admin_backups_restore.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/admin/backups` | Admin | — | — |
| POST | `/admin/backups` | Admin | no | Back up now. |
| GET | `/admin/backups/restore/{name}` | Admin | — | Confirmation modal. |
| POST | `/admin/backups/restore/{name}` | Admin | no | Restore this backup. |

### Admin → Covers (`src/routes/admin_covers.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| POST | `/admin/covers/check` | Admin | no | Check the cover files. |
| POST | `/admin/covers/repair/confirm` | Admin | no | Confirmation modal; changes nothing. |
| POST | `/admin/covers/repair` | Admin | no | — |

### Admin → Skills (`src/routes/admin_skills.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/admin/skills` | Admin | — | — |
| POST | `/admin/skills` | Admin | no | — |
| GET | `/admin/skills/new` | Admin | — | — |
| POST | `/admin/skills/{id}` | Admin | no | — |
| POST | `/admin/skills/{id}/active` | Admin | no | Switch on or off. |
| POST | `/admin/skills/{id}/delete` | Admin | no | — |
| GET | `/admin/skills/{id}/delete-modal` | Admin | — | — |
| GET | `/admin/skills/{id}/edit` | Admin | — | — |

### HTTP API v1 — bearer-token auth, no session (`src/routes/api_v1.rs`)

These routes authenticate with `Authorization: Bearer <key>` (or
`X-API-Key`), never with the session cookie, so `src/middleware/csrf.rs`
short-circuits the whole `/api/` prefix before its token check — the
`csrf` column below is therefore "not applicable" rather than "exempt".
Keys are minted and revoked in **Admin → API keys**; the scope
(read / write / propose) is carried by the key, which is why the role
column names the key rather than a user. Every scope may read; only a
`write` key passes `ApiKeyWrite`, and only a `propose` key passes
`ApiKeyPropose` (story 11-5, NFR44 — it guards the agent surface added
with `/api/mcp` in story 11-6).

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/api/v1/dewey/{prefix}` | API key *(read)* | n/a | Dewey suggestions for a prefix. |
| GET | `/api/v1/genres` | API key *(read)* | n/a | Genre vocabulary. |
| GET | `/api/v1/locations` | API key *(read)* | n/a | Storage-location tree. |
| GET | `/api/v1/series` | API key *(read)* | n/a | Series list. |
| GET | `/api/v1/titles` | API key *(read)* | n/a | Title list; paginated. |
| GET | `/api/v1/titles/{id}` | API key *(read)* | n/a | One title. |
| PATCH | `/api/v1/titles/{id}` | API key *(write)* | n/a | A read-only or propose key gets 403 here. |

### MCP endpoint — bearer-token auth, no session (`src/mcp/`)

Story 11-6 (#493). Same `/api/` CSRF short-circuit as API v1 (AR28 — the
frozen exempt-route allowlist is unchanged). Only a `propose` key passes
(`ApiKeyPropose`: 401 without a valid key, 403 `insufficient_scope` for a
`read` or `write` key). Stateless streamable HTTP, protocol revisions
`2025-11-25` and `2026-07-28`; tools are listed by `tools/list`. `Host`
and `Origin` are checked against `MYBIBLI_MCP_ALLOWED_HOSTS` /
`MYBIBLI_MCP_ALLOWED_ORIGINS` (403); the session resolver does not run on
this path (no anonymous `sessions` row).

| method | path | role | csrf | note |
|---|---|---|---|---|
| POST | `/api/v1/cover-uploads` | API key *(propose)* | n/a | A cover image as a file (multipart, part `file`) for `propose_cover`; body capped at 2 MiB + 64 KiB (413), 30 s timeout (408) — #587. |
| POST | `/api/mcp` | API key *(propose)* | n/a | JSON-RPC; body capped at ≈ 3.7 MiB (413), 30 s timeout (408) — #514. GET / DELETE answer 405. |

Read tools (soft-deleted rows never returned): `get_title`
(11-6, enriched in 11-7 with `has_cover` and `manually_edited_fields`),
`search_titles` and `search_contributors` (11-7 — 25 items per page,
`page` 1..=10000); `list_series`, `get_series` (positions, omnibus
flags, gaps computed as on the dashboard), `list_titles_without_cover`
and `list_titles_with_incomplete_metadata` (11-8; `get_series` returns
the series `version` since 11-12).

Proposal tools (11-12 on — they file a pending proposal for a Librarian or
Admin to decide — an Admin only for a merge — and never write the catalog,
NFR44): `propose_series_create`
and `propose_series_attach` (one proposal per series, mandatory http(s)
sources, refused while another proposal for the same series is pending).
`propose_series_update` (15-4) proposes a corrected name, type (open /
closed) and total, and the removal of expected tomes; a closed total below an
owned position or a live expected tome the proposal does not remove is
refused, naming the positions.
`propose_title_merge` and `propose_contributor_merge` (23-11) name two records
entered twice, the one to keep first; one pending proposal per pair in either
direction, refused for the pairs the merge pages refuse. A Librarian reads such
a proposal; only an Admin accepts (`POST /title/{id}/merge`,
`POST /contributor/{id}/merge`) or rejects it.
`propose_volume_value` (15-5, 16-3) proposes a volume's current value, the list
price at publication as a labelled stand-in for the purchase price, or both; the
list price fills an empty purchase price or replaces one of a listed inconsistent
shape (`list_volumes_to_value`, 15-6, lists the volumes to value first:
never valued, then the oldest estimates); amounts in the default currency only (no conversion), at most two
decimals, one pending value proposal per volume. `get_title` gives each
volume's edition note and amounts and the document's `default_currency`.
`propose_title_metadata` (11-13, 12-5, 23-7 … 23-9) proposes values for one
title: title, subtitle, description, publisher, publication year, Dewey code,
media type, genre, language, ISBN, page count, and contributors to add; each
field is stored next to the title's current value, unchanged fields are
dropped, invalid ones refused field by field. `clear` names the fields to
empty (subtitle, description, publisher, publication year, Dewey code, page
count only); `credits` removes a credit or changes its role, by the
`credit_id` `get_title` gives; the contributor's own record is never touched.
`propose_cover` (11-14) takes
the image as base64 (≤ 2 MiB, JPEG / PNG / WebP / GIF matching its declared
type, checked and re-encoded like a manual upload) and keeps it in
`<COVERS_DIR>/.staging`, never served by `/covers` (404 on any dot-segment);
a title that already has a cover gets a replacement proposal; a key holds at
most 100 pending cover proposals. The server
never fetches an agent-supplied URL (`docs/auth-threat-model.md` § 5.9).
Revoking a key (Admin → API keys) marks its pending proposals stale and
discards their staged covers.

History (11-15): `list_my_proposals` (read-only) lists the calling key's own
proposals — status, decision date, rejection reason, subject — never another
key's. A proposal equivalent to one rejected less than the resubmission delay
ago (Admin → System, default 90 days) is refused at filing with the date it
is accepted again; equivalence = same kind and target (series name folded /
series id / title + set of fields / title), across all keys.

### Shelf audit (CR #237) (`src/routes/audit.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/audit` | Librarian | — |  |
| POST | `/audit/clear-all` | Librarian | no |  |
| POST | `/location/{id}/mark-audit` | Librarian | no |  |
| POST | `/volume/{id}/clear-audit` | Librarian | no |  |
| POST | `/volume/{id}/mark-audit` | Librarian | no |  |

### Auth and language (`src/routes/auth.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| POST | `/language` | Anonymous | no | Language toggle (story 7-3). Requires CSRF token (story 8-2 added hidden `_csrf_token` to the nav-bar form). Anonymous visitors carry a CSRF token via the lazy-anonymous session row. |
| GET | `/login` | Anonymous | — | Accepts `?next=` (Task 3). Redirects Librarian+ to `/catalog`. |
| POST | `/login` | Anonymous | **yes** | No authenticated session at request time; `SameSite=Lax` mitigates login-CSRF. Frozen in `CSRF_EXEMPT_ROUTES`. |
| POST | `/logout` | Anonymous | no | Requires CSRF token. The nav-bar logout is a POST form (story 8-2). |

### Borrowers (`src/routes/borrowers.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| DELETE | `/borrower/{id}` | Admin | no | **Smoke-test 403 target (AC #9).** Destructive; stays Admin (decision 2a exception). |
| GET | `/borrower/{id}` | Librarian | — | — |
| POST | `/borrower/{id}` | Librarian | no | decision 2a. |
| GET | `/borrower/{id}/delete-modal` | Admin | — |  |
| GET | `/borrower/{id}/edit` | Librarian | — | decision 2a. |
| GET | `/borrowers` | Librarian | — | — |
| POST | `/borrowers` | Librarian | no | — |
| GET | `/borrowers/search` | Librarian | — | — |
| GET | `/contributor/{id}/delete-modal` | Librarian | — |  |
| GET | `/saved-searches/{id}/delete-modal` | Librarian | — |  |
| GET | `/series/{id}/delete-modal` | Librarian | — |  |

### Catalog and scanning (`src/routes/catalog.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/catalog` | Anonymous | — | AC #1. Scan-field + edit affordances template-gated. |
| POST | `/catalog/contributors/add` | Librarian | no | — |
| GET | `/catalog/contributors/form` | Librarian | — | — |
| POST | `/catalog/contributors/remove` | Librarian | no | — |
| GET | `/catalog/contributors/search` | Librarian | — | — |
| POST | `/catalog/contributors/update` | Librarian | no | — |
| DELETE | `/catalog/contributors/{id}` | Librarian | no | — |
| POST | `/catalog/scan` | Librarian | no | — |
| POST | `/catalog/scan-issue` | Librarian | no | — |
| POST | `/catalog/scan-with-type` | Librarian | no | — |
| POST | `/catalog/title` | Librarian | no | — |
| GET | `/catalog/title/fields/{media_type}` | Librarian | — | HTMX fragment. |
| GET | `/catalog/title/new` | Librarian | — | — |
| DELETE | `/catalog/title/{id}` | Librarian | no | — |
| DELETE | `/catalog/volume/{id}` | Librarian | no | — |
| POST | `/debug/session-timeout` | Admin | no |  |
| POST | `/session/keepalive` | Anonymous | no | No role check: a visitor with a session updates its `last_activity`; without a session token, 401. |
| DELETE | `/title/{id}` | Librarian | no |  |
| GET | `/title/{id}/contributor-form` | Librarian | — |  |
| DELETE | `/volume/{id}` | Librarian | no |  |
| GET | `/volume/{id}` | Anonymous | — | — |
| GET | `/volume/{id}/delete-modal` | Librarian | — |  |
| GET | `/volume/{id}/edit` | Librarian | — | — |
| POST | `/volume/{id}/update` | Librarian | no | — |
| POST | `/title/{id}/volumes` | Librarian | no | Add a volume from the title page. |
| GET | `/volume/{id}/move-modal` | Librarian | — | HTMX only (405 otherwise). |
| GET | `/volume/{id}/move/candidates` | Librarian | — | Titles the volume can move to. |
| GET | `/volume/{id}/move/selection` | Librarian | — | The chosen title. |
| POST | `/volume/{id}/move` | Librarian | no | Move the volume to another title. |

### Scan undo (#9) (`src/routes/catalog_undo.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| POST | `/catalog/undo` | Librarian | no |  |

### Contributors (`src/routes/contributors.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/contributor/{id}` | Anonymous | — | The remembered names are shown to Librarian and above. |

### Merging duplicates (epic 23, #591) (`src/routes/contributor_merge.rs`, `src/routes/title_merge.rs`)

A merge is final (no undo), hence Admin on every step, the page and the search
included.

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/contributor/{id}/merge` | Admin | — | Search, then the comparison (`?duplicate=`). `{id}` is the record kept. |
| POST | `/contributor/{id}/merge` | Admin | no | Carries the versions of both records; one that changed since gives 409, nothing merged. Also accepts a merge proposal. |
| GET | `/contributor/{id}/merge/modal` | Admin | — | UX-DR8 modal fragment, HTMX only (405 otherwise). |
| GET | `/contributor/{id}/merge/search` | Admin | — | JSON, at most 10 results, the kept record left out. |
| POST | `/contributor/{id}/remembered-names/forget` | Admin | no | Forgets a remembered name; no record changes. |
| GET | `/title/{id}/merge` | Admin | — | As for contributors; a refused pair (different codes, media types) shows no choice. |
| POST | `/title/{id}/merge` | Admin | no | Versions and shown state checked under locks (409 otherwise). Also accepts a merge proposal. |
| GET | `/title/{id}/merge/modal` | Admin | — | UX-DR8 modal fragment, HTMX only (405 otherwise). |
| GET | `/title/{id}/merge/search` | Admin | — | JSON; title, ISBN or `#id`. |

### Applying labels to titles and volumes (#443) (`src/routes/entity_labels.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| POST | `/title/{id}/labels/attach` | Librarian | no |  |
| POST | `/title/{id}/labels/{label_id}/detach` | Librarian | no |  |
| POST | `/volume/{id}/labels/attach` | Librarian | no |  |
| POST | `/volume/{id}/labels/{label_id}/detach` | Librarian | no |  |

### Home and search (`src/routes/home.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/` | Anonymous | — | Homepage with search. Librarian-only metadata-error badge is template-gated. |

### Home scan field (`src/routes/home_scan.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/scan` | Anonymous | — |  |

### The /labels page (#443) (`src/routes/labels_page.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/labels` | Librarian | — |  |
| GET | `/labels/{id}` | Librarian | — |  |

### Loans (`src/routes/loans.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| POST | `/debug/seed-overdue-loan` | Admin | no |  |
| GET | `/loans` | Librarian | — | — |
| POST | `/loans` | Librarian | no | — |
| GET | `/loans/scan` | Librarian | — | — |
| POST | `/loans/{id}/return` | Librarian | no | — |
| GET | `/loans/{id}/return-modal` | Librarian | — |  |

### Proposals (stories 11-16 … 11-19) (`src/routes/proposals.rs`, `src/routes/proposal_edit.rs`)

A **merge** proposal (23-11) is read by a Librarian, but every route below that
decides or edits — the two modals included — answers a Librarian 403
(`require_decider`). `/accept` refuses the kind for everybody: an Admin merges
through `POST /title/{id}/merge` or `POST /contributor/{id}/merge`.

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/proposals` | Librarian | — | List of agent proposals; `?status=` (default `pending`, `all`), `?kind=`, `?page=`. |
| GET | `/proposals/{id}` | Librarian | — | Detail: items by shape, sources (`target="_blank" rel="noopener noreferrer"`). |
| GET | `/proposals/{id}/cover` | Librarian | — | The staged JPEG of a pending cover proposal (`Cache-Control: no-store`); the file name comes from the proposal, never from the URL. `/covers` never serves `.staging`. |
| GET | `/proposals/{id}/reject-modal` | Librarian | — | UX-DR8 modal fragment, HTMX only (405 otherwise). |
| POST | `/proposals/{id}/reject` | Librarian | no | Optimistic lock on `version`; optional reason ≤ 1000 characters; discards a staged cover after the commit. |
| GET | `/proposals/{id}/accept-modal` | Librarian | — | 11-17 / 11-18 — UX-DR8 modal fragment for a pending proposal of any kind but `merge`, HTMX only (405 otherwise); requires the page's `version`. |
| POST | `/proposals/{id}/accept` | Librarian | no | 11-17 / 11-18 — optimistic lock on `version`; staleness (versions + catalog state) re-checked under locks; applies the proposal (series, metadata or cover) in one transaction, or marks it stale; a cover is promoted from staging after the commit. |
| POST | `/proposals/{id}/items/{item_id}` | Librarian | no | 11-19 — edit one line of a pending proposal (inline form); filing rules re-applied; the agent's values kept in `original_values`. |
| GET | `/proposals/{id}/items/{item_id}/remove-modal` | Librarian | — | 11-19 — UX-DR8 modal fragment, HTMX only (405 otherwise); refuses a line that cannot be removed (series line, cover line, last metadata line). |
| POST | `/proposals/{id}/items/{item_id}/remove` | Librarian | no | 11-19 — soft-deletes the line (kept on record, never applied). |

### Storage locations (`src/routes/locations.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/location/{id}` | Anonymous | — | — |
| GET | `/locations` | Anonymous | — | AC #1 "location browse page". |
| POST | `/locations` | Librarian | no | decision 1a. |
| GET | `/locations/next-lcode` | Librarian | — | decision 1a. Used by create form. |
| DELETE | `/locations/{id}` | Admin | no | Destructive; stays Admin (decision 1a exception). Used as smoke-test 403 candidate. |
| POST | `/locations/{id}` | Librarian | no | decision 1a. |
| GET | `/locations/{id}/edit` | Librarian | — | decision 1a. |
| GET | `/locations/{id}/delete-modal` | Admin | — | — |

### Saved searches (#367) (`src/routes/saved_searches.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| POST | `/saved-searches` | Librarian | no |  |
| POST | `/saved-searches/{id}/delete` | Librarian | no |  |
| POST | `/saved-searches/{id}/rename` | Librarian | no |  |
| GET | `/saved-searches/{id}/rename-modal` | Librarian | — |  |

### Series (`src/routes/series.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/series` | Anonymous | — | — |
| POST | `/series` | Librarian | no | — |
| GET | `/series/new` | Librarian | — | — |
| DELETE | `/series/{id}` | Librarian | no | — |
| GET | `/series/{id}` | Anonymous | — | — |
| POST | `/series/{id}` | Librarian | no | — |
| GET | `/series/{id}/edit` | Librarian | — | — |
| POST | `/series/{id}/expected-tomes` | Librarian | no | 11-11 — create an expected tome (303 to the series; refusal re-renders the form, 422). |
| GET | `/series/{id}/expected-tomes/new` | Librarian | — | 11-11 — full-page form; `?position=N` pre-fills a gap. |
| POST | `/series/{id}/expected-tomes/{tome_id}` | Librarian | no | 11-11 — update (optimistic lock on `version`; a settled tome is refused). |
| GET | `/series/{id}/expected-tomes/{tome_id}/edit` | Librarian | — | 11-11 — full-page form. |
| GET | `/series/{id}/expected-tomes/{tome_id}/delete-modal` | Librarian | — | 11-11 — UX-DR8 modal fragment, HTMX only (405 otherwise). |
| POST | `/series/{id}/expected-tomes/{tome_id}/delete` | Librarian | no | 11-11 — soft delete; answers `HX-Redirect` to the series. |
| POST | `/series/{id}/expected-tomes/{tome_id}/wishlist` | Librarian | no | 11-11 — adds the tome to the wish list (note "Series «name», tome N"); a duplicate or an owned tome adds nothing. |
| GET | `/series/search` | Librarian | — | — |

### First-launch setup wizard (story 8-8) (`src/routes/setup.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/setup` | Anonymous, then Admin | — | 404 once the wizard has completed — single-use. Anonymous only while no active administrator exists; from then on it requires Admin, as the later steps always do (anonymous → `/login?next=/setup`, Librarian → 403). The setup gate does not protect these routes: they are on its whitelist. |
| POST | `/setup/complete` | Admin | no | Writes `setup_completed_at`; the gate becomes a no-op forever after. |
| POST | `/setup/step-1` | Anonymous, then Admin | no | Creates the first admin and authenticates the session. With an administrator already there it rewrites that account (the "Previous" path): Admin only, checked again right before the write. |
| POST | `/setup/step-2` | Admin | no | Provider API keys. |
| POST | `/setup/step-3` | Admin | no | Preferences. |

### Valuation and statistics (`src/routes/stats.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/stats/value` | Librarian | — |  |

### Title lifecycle (`src/routes/title_lifecycle.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/title/{id}/delete-modal` | Librarian | — |  |

### Titles (`src/routes/titles.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/title/{id}` | Anonymous | — | — |
| POST | `/title/{id}` | Librarian | no | — |
| POST | `/title/{id}/confirm-metadata` | Librarian | no | — |
| POST | `/title/{id}/cover` | Librarian | no |  |
| GET | `/title/{id}/cover/upload-modal` | Librarian | — |  |
| GET | `/title/{id}/edit` | Librarian | — | — |
| GET | `/title/{id}/metadata` | Anonymous | — | Embeds Librarian-only edit/redownload buttons; template-gated. |
| POST | `/title/{id}/redownload` | Librarian | no | — |
| POST | `/title/{id}/series` | Librarian | no | — |
| POST | `/title/{id}/series-remove` | Librarian | no | — |
| POST | `/title/{id}/series/{assignment_id}/remove` | Librarian | no | — |
| GET | `/title/{id}/series/create` | Librarian | — | Modal: create a series from the title. |
| POST | `/title/{id}/series/create` | Librarian | no | — |
| POST | `/title/{id}/series/{assignment_id}/position` | Librarian | no | Change the tome number. |

### Wishlist (`src/routes/wishlist.rs`)

| method | path | role | csrf | note |
|---|---|---|---|---|
| GET | `/wishlist` | Anonymous | — | On purpose (household sharing); the actions are template-gated. |
| POST | `/wishlist` | Librarian | no |  |
| GET | `/wishlist/export.pdf` | Anonymous | — | As the list. |
| GET | `/wishlist/new` | Librarian | — |  |
| POST | `/wishlist/preview-isbn` | Librarian | no |  |
| GET | `/wishlist/print` | Anonymous | — | As the list. |
| DELETE | `/wishlist/{id}` | Librarian | no |  |
| GET | `/wishlist/{id}` | Anonymous | — | As the list. |
| GET | `/wishlist/{id}/delete-modal` | Librarian | — |  |

When a role here looks wrong, check the handler before trusting the row.
