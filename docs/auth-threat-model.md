# mybibli Auth Threat Model

**Status:** authoritative baseline for changes to the session, cookie, CSRF and login surfaces, and (epic 11) the API-key / MCP agent surface.
**Scope:** what the auth layer defends against, what it does not, and why the current posture is appropriate for the deployment shape.
**Audience:** maintainers reviewing PRs that touch `src/middleware/auth.rs`, `src/middleware/csrf.rs`, `src/routes/auth.rs`, the `sessions` schema, any cookie set/read code, `src/middleware/api_key.rs`, `src/mcp/`, or the proposal pages.

This document closes the four-deferral chain captured in [#17](https://github.com/guycorbaz/mybibli/issues/17) (sub-items deferred across stories 1-2, 7-1, 7-3, and a CodeQL alert). It is referenced from `README.md` § Security and `CLAUDE.md` § Architecture.

---

## 1. Deployment shape

mybibli ships as **single-tenant**: one library instance per deployment. The reference operator is a household running it on a Synology NAS (or equivalent home server) for personal collection management, with an optional small-association mode (a literature club, a school book corner) where a handful of trusted librarians share the catalog.

| Property | Value |
|---|---|
| Tenancy | Single (one DB, one set of users, one `AppSettings` row family) |
| Network | LAN by default; optional reverse-proxy with TLS termination for external access |
| Operator count | 1 admin in 95% of installs; up to ~5 librarians in association mode |
| Trust posture | LAN clients are trusted-by-default at the network layer; the auth surface enforces the role boundary, not the network boundary |
| Stake of data | Catalog metadata + borrower contact info + loan history. Recoverable from backup. Not financially sensitive, not regulated. |

The single-tenancy is a load-bearing assumption — several design choices in CLAUDE.md § Architecture follow from it (no per-user authorization scope, MariaDB deadlock retry instead of a topology fix, one global `AppSettings`). Re-opening multi-tenancy would re-open this threat model.

---

## 2. Trust boundaries

| Boundary | Inside | Outside |
|---|---|---|
| Browser ↔ app | The authenticated session (cookie value + DB-side `sessions` row) | The page DOM (anything reachable from `document`), browser extensions, other tabs in the same browser profile |
| App ↔ DB | The mybibli process holding the `mysql://` connection pool | Anything else on the host or LAN |
| LAN ↔ Internet | The home network (router, NAS, household devices) | The internet at large, including drive-by visits to attacker-controlled sites |
| Reverse-proxy ↔ app | TLS-terminated HTTPS traffic from the operator's proxy of choice (Nginx, Caddy, Traefik) | The proxy itself is operator-managed and not part of mybibli |

CSRF protection lives at the **Browser ↔ app** boundary. The other three boundaries are operator-controlled (DB credentials, LAN security, proxy config) and are out of scope for this document.

---

## 3. Attacker models considered

### 3.1 Drive-by browser
A household member or visitor opens an attacker-controlled site while logged into mybibli in another tab. The site attempts:

- A POST to `/catalog/scan`, `/loans`, `/locations`, … to corrupt the catalog
- A POST to `/admin/users/{id}/deactivate` to lock the admin out
- A POST to `/logout` (just to annoy)

**Defense:** CSRF synchronizer token middleware (`src/middleware/csrf.rs`, story 8-2). Every state-changing method (POST, PUT, PATCH, DELETE) is required to carry a `_csrf_token` hidden form input or an `X-CSRF-Token` header matching the session's stored token. The token is minted per session row, compared via constant-time `subtle::ConstantTimeEq`, and never leaks to JS-readable surfaces (`HttpOnly` cookie holds the session ID; the CSRF token lives in a `<meta>` tag readable by same-origin scripts only).

The exempt-route allowlist is frozen at exactly `[("POST", "/login")]` and policed by `src/templates_audit.rs::csrf_exempt_routes_frozen` — adding a new route to that list requires editing both the constant and the test.

### 3.2 LAN-local opportunist
Another device on the LAN (a roommate's laptop, a smart fridge, a guest's phone) tries to access mybibli. Two sub-cases:

- **Anonymous browse**: the catalog is intentionally public to anonymous viewers (UX-DR1). No defense; this is *by design*.
- **Writes**: blocked at the role boundary. Anonymous users hit `/login` on any state-changing route (`src/middleware/auth.rs::Session` extractor → 303 + `next=…`).

If the operator does not want anonymous reads to be reachable on the LAN, they must put a reverse proxy in front and gate at the network layer. The app does not implement IP allowlisting.

### 3.3 Post-compromise lateral
An attacker gains LAN access (e.g., compromised guest device) and tries to escalate via the app:

- **Brute-force login**: failures are answered more and more slowly, up to 8 seconds, and passwords are checked two at a time (§ 5.4); a client that hangs up without waiting is bounded by the second point only, and by a rate limit at the proxy layer if any. Acceptable because the attacker would need to first compromise the LAN (a much larger boundary) AND a brute-force attempt against argon2id passwords scales poorly.
- **Session theft via XSS**: mitigated by strict CSP (no `unsafe-inline`, no `unsafe-eval`, no inline scripts; see `src/middleware/csrf.rs::csp` and story 7-4) which prevents the canonical token-exfil vector. The session cookie is `HttpOnly` so even a CSP bypass via approved scripts (which would require an upstream CDN compromise — out of scope) does not expose the token to JavaScript.
- **Lateral via stolen DB credentials**: out of scope; the DB credentials are managed by the operator and the threat is "the operator was compromised", which subsumes this.

### 3.4 Out of scope

- Physical access to the NAS (operator's responsibility)
- TLS man-in-the-middle on the LAN (operator's responsibility — use HTTPS via reverse proxy if needed)
- Compromised pre-built Docker image (Docker Hub TLS + image signing; not mybibli's surface)
- Nation-state actors with a 0-day in Axum / SQLx / MariaDB (we patch when CVEs land — see `cargo audit` in CI)

---

## 4. What mybibli defends against

| Defense | Lives in | Test/audit |
|---|---|---|
| **CSRF synchronizer token** on every state-changing method | `src/middleware/csrf.rs` | `src/templates_audit.rs::forms_include_csrf_token` (every `<form method="POST">` in Askama templates carries `_csrf_token`); `csrf_exempt_routes_frozen` (allowlist is `[("POST", "/login")]` and nothing else) |
| **SameSite=Lax** session cookie | `src/middleware/auth.rs` | Unit test on cookie attributes; rationale in CLAUDE.md (downgraded from Strict in 7-3 so the language-toggle POST works) |
| **HttpOnly** session cookie | `src/middleware/auth.rs` | Same |
| **Server-authoritative session expiry** — the cookie's `Max-Age` (issue #418, see § 5.5) is a browser-retention hint only; expiry is enforced by `SessionModel::is_expired` on `sessions.last_activity` | `src/middleware/auth.rs::resolve_stored` | `tests/session_cookie_collision.rs` (cookie attributes + rolling refresh) |
| **Session rotation on login** — pre-login session token is invalidated, a fresh row is issued | `src/services/auth::authenticate_session` | Unit test in `services/auth.rs` |
| **A new password ends the sessions (story 23-14)** — every session of the account, except the one the acting administrator is using; a sign-in still checking the old password is refused | `src/models/user.rs::update`, `src/models/session.rs::{end_all_of_user_in, insert_signed_in}` | `tests/password_change_sessions.rs`, unit tests in `models/user.rs` |
| **No start with the seeded accounts (story 23-14)** — when they cannot be removed, mybibli refuses to start | `src/services/startup.rs` | `tests/seed_gate.rs` |
| **Covers fetched from public addresses only (story 23-14)** — see § 5.9 | `src/services/cover_client.rs` | Unit tests there and in `services/cover.rs` |
| **Last-active-admin guard** — refuses to deactivate the last admin or self-deactivate the current session's user | `src/services/users.rs` | Unit + DB-integration tests; defense against admin lockout via UI |
| **Scanner-guard** — captures `keydown` while a modal is open to prevent USB scanner bursts from leaking into the modal's default-focused button | `static/js/scanner-guard.js` | Documented as story-7-5 invariant; no specific unit test (browser-side) |
| **Constant-time token compare** — defeats timing-based token-recovery attempts | `src/middleware/csrf.rs` via `subtle::ConstantTimeEq` | Type system; the wrong-comparison branch wouldn't compile |
| **Strict CSP** — `script-src 'self'`, `style-src 'self'`, no `unsafe-inline` / `unsafe-eval` | `src/middleware/csrf.rs::csp` + `src/templates_audit.rs::templates_have_no_inline_scripts_styles_or_event_handlers` | Story 7-4; toggle via `CSP_REPORT_ONLY=true` for observation mode |
| **Anonymous-session purge** — `sessions` rows for anonymous visitors expire after 7 days of inactivity | `src/tasks/anonymous_session_purge.rs` | `purges_old_anonymous_rows_only` integration test |
| **Anonymous rows only when used (story 21-7)** — a row is stored only by an answer that carries its CSRF token; a state-changing request whose cookie names no row is refused like a cookieless one (§ 5.12) | `src/middleware/auth.rs::serve_unstored`, `src/middleware/csrf.rs` (`UnstoredSession`) | `middleware::auth` router tests (row counts per answer shape), `tests/cookieless_requests.rs`, `tests/e2e/specs/security/session-dead-cookie.spec.ts` |
| **CSRF token never logged** | `tracing` macros never bind the raw token | Code review |
| **MCP endpoint `/api/mcp` (story 11-6)** — `propose`-scope bearer key only (no cookie, no session row); `Host` checked against `MYBIBLI_MCP_ALLOWED_HOSTS` (default loopback names) and any present `Origin` against `MYBIBLI_MCP_ALLOWED_ORIGINS` (default none) — DNS-rebinding defence in depth for a LAN-only endpoint (NFR43); request body capped (NFR45); only protocol revisions `2025-11-25` / `2026-07-28` | `src/mcp/` (guard in `mod.rs`, Host/Origin/body cap configured in `transport.rs`) | `tests/mcp_endpoint.rs` |
| **`propose` scope (story 11-5, NFR44)** — the only scope `/api/mcp` accepts (`ApiKeyPropose`); a `propose` key passes `ApiKeyAuth` on `/api/v1` GETs but never `ApiKeyWrite`, and no MCP tool writes catalog rows: proposal tools insert into `proposals` / `proposal_items` (and stage a re-encoded cover) only | `src/middleware/api_key.rs`, `src/mcp/tools/` | `tests/api_key_propose_scope.rs` (key matrix), `tests/mcp_endpoint.rs`, registry test in `src/mcp/tools/mod.rs` (propose tools flagged not read-only), `no_sql_under_src_mcp` |
| **Proposals decided by a person (stories 11-16 … 11-19)** — every `/proposals*` route requires Librarian+ and CSRF, and deciding a merge requires Admin; acceptance re-checks the proposal under row locks and applies nothing when its subject moved (§ 5.10) | `src/routes/proposals.rs`, `src/routes/proposal_edit.rs`, `src/services/acceptance.rs` | `tests/proposals_page.rs`, `tests/proposals_access.rs`, `tests/proposal_accept_series.rs`, `tests/proposal_accept_metadata_cover.rs`, `tests/proposal_edit.rs`, `tests/merge_proposals.rs` |
| **Merges by an Admin only (epic 23)** — a merge has no undo, so every merge route (page, search, confirmation, merge, forgetting a remembered name) requires Admin; the merge applies to the versions the page showed or not at all, and leaves an `admin_audit` row | `src/routes/contributor_merge.rs`, `src/routes/title_merge.rs`, `src/services/contributor_merge.rs`, `src/services/title_merge.rs` | `tests/contributor_merge.rs`, `tests/title_merge.rs`, `tests/title_merge_write.rs` |

---

## 5. What mybibli does NOT defend against (accepted posture)

### 5.1 `MYBIBLI_COOKIE_SECURE=false` by default

The session and `lang` cookies are emitted **without** the `Secure` attribute when `MYBIBLI_COOKIE_SECURE` is unset or `false`. This is intentional for the LAN HTTP dev/home-server case: a `Secure` cookie is silently rejected by the browser over plain HTTP, which would make the entire auth flow unusable on a NAS that does not have HTTPS configured.

| Deployment shape | Recommended flag value | Why |
|---|---|---|
| Local dev (`docker compose up`) | `false` (default) | localhost HTTP; `Secure` would block login |
| LAN-only NAS (HTTP) | `false` (default) | LAN HTTP; same reason; threat model accepts that LAN is trust-boundary-equivalent for this surface |
| Production behind a TLS reverse proxy | **`true`** | The proxy terminates HTTPS; the cookie should be transmitted over HTTPS-only; LAN HTTP is not a use case |

Operators running behind a TLS proxy MUST set `MYBIBLI_COOKIE_SECURE=true` in their `.env`. The flag is documented in `README.md` § Configuration and `.env.example`.

This addresses CodeQL alert #10 (`Cookie missing Secure flag`) — the alert is accepted-as-suppressed for the default LAN HTTP path; the flag handles the HTTPS path correctly. If CodeQL re-raises the alert after a code change, re-read this section before silencing or refactoring.

### 5.2 `lang` cookie shares the session cookie's posture

The `lang` cookie (set when a user toggles UI language via the nav-bar control) carries `SameSite=Lax` and follows the same `MYBIBLI_COOKIE_SECURE` toggle as the session cookie. Rationale: the cookie has zero auth/auth-z payload (just `en` or `fr`), and aligning its attributes with the session cookie's keeps the cookie-policy story uniform. Tampering with the `lang` cookie has no security impact — at worst, the attacker forces a language switch.

This addresses the story 7-3 deferral from #17.

### 5.3 No per-user authorization scope (admin = god)

Any Admin can manipulate any other Admin's account, settings, or audit trail. There is no "you can only edit users you created" scope. Rationale: single-tenant households have 1 admin in 95% of installs; multi-admin associations operate on trust ("the librarian club"). See CLAUDE.md § Single-tenant.

The only ownership-style guard is the **self-deactivate** + **last-active-admin** pair in `src/services/users.rs`, both of which protect against accidental lockout, not against malicious admin behavior.

### 5.4 Repeated login failures are slowed down, never refused

Since v1.34.0 (#830) the application slows down repeated failures on `POST /login` (`src/services/login_slowdown.rs`); before, throttling was left to the operator's reverse proxy.

- **No account is ever locked, no attempt is refused.** The password is checked first; only the answer to a failure is held back. The right password is never held back, even while someone else is trying passwords on the same account or from the same address; it only takes its turn in the queue of checks (below).
- **Waits:** the first three failures are answered at once, then 1, 2, 4 and 8 seconds; 8 seconds is the most.
- **What is counted:** failures per client address (an IPv6 /64 counts as one) and per account name; the higher count decides. Forwarding headers are believed only from `MYBIBLI_TRUSTED_PROXIES`: behind another proxy all clients share its address, which makes failures slower for all of them; a right password only takes its turn in the queue (below).
- **Forgotten** after 15 minutes without a failure, by a successful login (its address and its account), and by a restart: the counts are in memory only, 2 048 at most.
- **What the wait does not do.** It slows people and simple tools that read the answer. A right password being answered at once, silence already means "wrong": a client that hangs up and tries again, or sends attempts side by side, never spends the wait.
- **What bounds such a client** is the password check: two at a time in the whole instance, away from the async workers. All the addresses past their three free failures share one of the two places, so a flood from one address leaves the other place to the household. Behind a proxy that is not in `MYBIBLI_TRUSTED_PROXIES` everyone shares one address, and then the queue.
- **An unknown name** costs the same check, and the same waits for the same spelling, as a known one; the message is the same. (Two spellings the database holds equal, such as `anna` and `ánna`, share one count only when the account exists.)

Rationale: brute-forcing argon2id with `m=19456, t=2, p=1` stays slow at NAS scale, a few to a few tens of attempts a second for the whole instance; strong passwords and a rate limit at the reverse proxy remain the defence against a determined attacker. Nothing here gives anyone a way to lock the household out.

### 5.5 Persistent (Max-Age) authenticated session cookie

Since issue #418 the authenticated session cookie carries `Max-Age` equal to the configured inactivity timeout (`session_inactivity_timeout_hours`, default 4 h, admin-editable in `/admin?tab=system`), re-issued on every authenticated response (rolling window). Before #418 it was a pure session cookie (no `Max-Age`), and iPadOS Safari discards those on screen-lock — the reference operator was logged out between two barcode-scanning batches while the server-side session was still fresh.

Accepted trade-off: a persistent cookie survives browser restarts within the timeout window, so a shared/stolen device stays signed in slightly longer than a pure session cookie would allow. This is acceptable for the single-tenant LAN shape because (a) the server remains authoritative — `SessionModel::is_expired` checks `sessions.last_activity` on every request, and an admin-side deactivation or timeout reduction takes effect on the next request regardless of what the browser holds; (b) the pure-session-cookie behavior it replaces was itself inconsistent across browsers (desktop browsers with "restore tabs" resurrect session cookies anyway); (c) the timeout ceiling is clamped to 720 h by `validate_session_timeout_hours`.

Anonymous-session cookies are unaffected: they keep their fixed 7-day `Max-Age` aligned with the anonymous purge window (story 8-2) and do NOT roll.

### 5.6 No CSRF on `POST /login`

`POST /login` is the *only* member of the `CSRF_EXEMPT_ROUTES` allowlist. The freeze is policed by `csrf_exempt_routes_frozen`. Rationale: a pre-auth user has no session row yet, hence no token to validate; the login form is the bootstrap surface for the token chain. The token is rotated immediately on successful authentication.

Adding routes to the allowlist is a hard ask — any new exempt route requires updating both the constant and the test, and ideally a comment in this document explaining why.

### 5.7 `MYBIBLI_RESET_ADMIN` writes the recovery password to the log (CR #459)

The one-shot startup hatch (`MYBIBLI_RESET_ADMIN=<username>`, `src/services/admin_reset.rs`) resets an active administrator's password to a random 144-bit string, invalidates every session for that account, writes the credentials at `WARN` to stdout **and the rotated log file**, then exits non-zero until the variable is removed.

Accepted trade: the generated password is readable by anyone with access to the log volume. This grants nothing new — whoever can set the env var already controls `docker-compose.yml`, and whoever can read `/var/log/mybibli` on the host could equally read or rewrite the database. The password is one-time in practice: the operator is expected to log in and change it, and a *forgotten* variable re-randomises it on every boot instead of pinning a known value (that refusal-to-start is the load-bearing design point). The hatch refuses unknown, deactivated, and non-admin accounts, and each use leaves an `admin_audit` row (`admin_password_reset_hatch`) attributed to the SYSTEM user.

### 5.8 The MCP endpoint is for the LAN, not the Internet (story 11-6)

`/api/mcp` carries a bearer API key in every request. On the default LAN-HTTP deployment the key crosses the LAN in clear, as `/api/v1` keys do; the posture of § 5.1 applies. The endpoint is meant for an agent running on the librarian's machine on the same LAN (NFR43) and must never be published to the Internet. The `Host` allowlist is a DNS-rebinding defence, not an access control. The checks run in this order: API key (401 / 403), protocol-version header (400), then `Host` / `Origin` (403) inside the transport, and finally — in the tool handlers — the effective revision of a request sent without the version header (JSON-RPC `-32022`). A rebinding page holds no key, so it is refused at the first step and never reaches the MCP layer. Accepted trade-off of that order: a request from a disallowed `Host` still costs one key verification (argon2) and, with a valid key, updates the key's `last_used_at` before being refused; and the endpoint sends no CORS headers, so browser pages cannot call it at all. A `propose` key cannot write catalog data (NFR44); the worst a leaked key can do is read the catalog and, from story 11-9 on, file proposals the librarian must review (and, from 11-14, stage a bounded number of re-encoded cover images — § 5.9).

### 5.9 Agent-supplied URLs are never fetched; proposed covers are bytes (story 11-14)

The server makes **no outbound request on behalf of an agent**. `propose_cover` receives the image itself (base64 in the JSON-RPC body, or a file uploaded to `POST /api/v1/cover-uploads` and named by its token, story 16-4), never a URL to download; every proposal's `sources` are validated (http/https only, no embedded credentials, bounded — D-11-9-5) and stored as provenance for the librarian, never dereferenced. There is therefore no server-side request forgery surface on `/api/mcp`: no scheme, private / loopback / link-local address, redirect or DNS-rebinding policy is needed because nothing is fetched. **Rule for any future tool or page that would fetch an agent-supplied URL:** http/https only; resolve the host once and refuse loopback, private (RFC 1918 / ULA), link-local (169.254/16, fe80::/10, cloud metadata) and unspecified addresses, then connect to that resolved address; follow no redirect (or re-check each hop); bound time and body as `CoverService::download_bytes` does (#479); trust the magic bytes, not `Content-Type`. `services::cover_client::CoverClient` applies these rules to any cover address (story 23-14), redirects included. Limit: on a LAN using global IPv6 addresses, a local machine looks public to it. `MYBIBLI_ALLOW_PRIVATE_COVER_HOSTS`, for the E2E stack only, lifts its address check.

The image is checked before anything is written: decoded size ≤ 2 MiB (the manual upload's effective bound), signature JPEG / PNG / WebP / GIF matching the declared type, decoded under the #479 limits, then **re-encoded** (≤ 400 px wide, JPEG 80) — the original bytes never reach disk, so a polyglot or crafted file is neutralised. The re-encoded file waits in `<COVERS_DIR>/.staging` under a random name; the `/covers` static route answers 404 for any dot-segment (raw or `%2e`), so an unreviewed image is never publicly reachable (the path is percent-decoded before the check, so an encoded `/` cannot hide one). `/api/mcp` bodies are capped at ≈ 3.7 MiB (base64 of 2 MiB + 1 MiB envelope) and requests time out after 30 s (#514); at most two cover filings (image decode included) run at once server-wide, and a key may hold at most 100 pending cover proposals, so a leaked `propose` key can neither exhaust memory with parallel calls nor fill the covers volume. A timed-out call may still complete its filing (the filing runs to its end once started).

An upload (story 16-4) goes through the same checks and the same re-encode before anything is written. Its token is random, bound to the key that uploaded (a foreign, unknown, used or expired token gets one same answer), single-use and valid 30 minutes, shorter than the staging purge's grace, so a live token's file is never purged. A key holds at most 20 live uploads, and a new upload removes that key's expired rows and files first; files whose rows the purge already removed leave at its next tick once past the grace, so a key's files stay bounded. The route shares the encode limit above, the permit being owned by a task that outlives a disconnected client, so a leaked `propose` key can neither fill the disk nor multiply decodes through it. Revoking a key needs no extra step: its tokens can no longer be presented, and its files leave with the staging purge. Like `/api/mcp`, the route takes no CSRF token and mints no session row.

### 5.10 Agent content is untrusted (stories 11-9 … 11-20)

Everything an agent sends — series and title names, descriptions, contributor names, source URLs, images — is **attacker-controlled input** as far as the app is concerned: the agent may be wrong, may have read a page written to manipulate it (prompt injection), or the `propose` key may have leaked. The defences do not try to judge the content; they make sure it can neither execute nor apply itself:

- **Nothing applies without a person.** A proposal is inert data until a Librarian or Admin (a merge: an Admin) accepts it on `/proposals/{id}` (CSRF, role check). An agent cannot accept, edit or reject, and cannot see other keys' proposals (`list_my_proposals` is scoped to the calling key).
- **Validated at filing, re-validated at acceptance.** Filing applies the web forms' rules and more (bounded lengths and counts, control / zero-width / direction characters refused in one-line values, NFC normal form, ISBN checksums, positions ≤ 10 000, ≤ 1000 items and 1 MiB per proposal, JSON depth ≤ 20). Acceptance parses the stored lines again (a malformed line is refused, nothing applied) and checks the catalog's live state under row locks (a moved subject marks the proposal stale) — so a librarian's edit or a stored row can never smuggle in what filing would refuse.
- **Escaped on display.** The review pages render every agent value through Askama's escaping — no `|safe` in `templates/pages/proposals.html`, `proposal_detail.html` or `fragments/proposal_detail_body.html`; values of unknown shape are shown as escaped JSON. The accept / reject / remove modals pass their body through the UX-DR8 macro's `|safe`, so every agent value in them is `html_escape`d by the handler first (`routes/proposals.rs`, `routes/proposal_edit.rs`) — a new modal must keep that invariant. Strict CSP (§ 4) is the second layer.
- **Sources are links, never fetched.** Only `http(s)` URLs without embedded credentials are stored (D-11-9-5); the page links them with `target="_blank" rel="noopener noreferrer"` and renders any other stored string as text. The server never dereferences them (§ 5.9).
- **Images are re-encoded and private** (§ 5.9): the staged file is the server's own JPEG, never served by `/covers`, reachable only by a Librarian through `/proposals/{id}/cover` while the proposal is pending.
- **Accepted values are owned by the librarian.** Fields written or emptied by an acceptance, and a corrected contributor list, are marked hand-edited (`manually_edited_fields`), so a later automatic metadata or cover download never overwrites what a person approved — and an agent cannot use the automatic pipeline to undo a decision. Media type, genre and ISBN carry no mark: no download writes them.
- **Series changes and volume values (stories 15-4, 15-5)** write fields no automatic pipeline writes (`series.name` / type / total, `volumes.current_value` / `purchase_price`), so there is nothing to mark: what a person accepted stays until a person changes it. A series change cannot drop a total below an owned position or a live expected tome it does not remove, nor remove an owned (settled) tome. A value is only ever written in the library's `default_currency` (another currency is refused at filing, stale at acceptance — no conversion), with at most two decimals (never rounded); a list price only fills an empty purchase price and is labelled as a stand-in. The read tools added with them (`list_volumes_to_value`, amounts in `get_title`) expose volume amounts to a `propose` key — values the librarian chose to record, no borrower or loan data.
- **Emptied fields and corrected credits (stories 23-8, 23-9).** A proposal can now take something away: empty one of six fields (never the title, media type, genre, language or ISBN), remove a contributor from a title, or change their role. The loss is written in words on the review page and in the accept confirmation; the contributor's own record is never deleted; a field or a credit that changed since the filing makes the proposal stale. A credit is named by its `credit_id`, looked up on the proposal's own title only.
- **Remembered names (story 23-4).** After a merge, the name that disappeared may be remembered: a source or an accepted proposal that brings it credits the kept contributor. Only an Admin creates such a name (the box of the merge) or forgets one; an agent cannot. A live contributor of that name always wins, and a name typed by hand never reads the list.
- **A merge is decided by an Admin only (story 23-11).** `propose_title_merge` and `propose_contributor_merge` name a pair of records, never the values to keep. A merge is final, so every route that decides or edits such a proposal refuses a Librarian (`require_decider`, 403), and the general accept action refuses the kind: an Admin compares both records on the proposal's page, chooses, and confirms, through the same code and the same checks as a merge started by hand (stories 23-4, 23-6). A record changed since the filing outdates the proposal.
- **Bounded volume.** The resubmission delay blocks equivalent re-filings library-wide after a rejection (default 90 days), a key holds at most 100 pending cover proposals, and revoking the key marks all its pending proposals stale and deletes their staged images.

Accepted residual risk: a librarian can still accept a plausible but wrong value (the sources are shown so it can be checked), and a pending proposal's text is visible to every Librarian+ account. Agent-facing messages (MCP) are English and never echo database text — except the skills of § 5.11, whose whole point is to be read by the agent.

### 5.11 Skills are admin-trusted text served to the agent (stories 15-2, 15-3)

Skills are Markdown instructions an Admin writes in Admin → Skills (story 15-2). Story 15-3 serves the live, active ones to the agent three ways: the `initialize` / `server/discover` instructions list their names and one-line descriptions (at most 20 entries, whose lines take at most 4 000 characters, then a "… and K more" line), `prompts/list` / `prompts/get` let the librarian send one from the client, and the read-only tool `get_skill` returns a body. They flow the other way from § 5.10: **admin text delivered to the agent**, not agent text delivered to the app. Consequences:

- **No capability.** A skill is text in the model's context, nothing more. Reading it goes through the same chain as any MCP request (§ 5.8: `propose` key, version header, Host / Origin) — a `read` or `write` key is refused before the skills are read — and it widens nothing: the tools a `propose` key reaches, and NFR44 (the catalog is never written through `/api/mcp`), stay exactly as they are whatever a skill says. A skill that tells the agent to "accept" or "write" can only make it file proposals a person reviews.
- **Treat a skill like any instruction given to the agent.** An Admin who pastes text from elsewhere into a skill hands it to the agent as house rules: prompt injection written into a skill is injection by the Admin's hand. Every Admin can edit every skill (§ 5.3). The agent receives the body exactly as typed (no Markdown rendering, no rewrite); the web never renders it as HTML (escaped `<textarea>` / `<pre>`, story 15-2).
- **Inactive and trashed skills are never served.** Every read filters `deleted_at IS NULL AND active = TRUE`, on each request: a deactivation or a deletion takes effect on the agent's next request (no cache). An unknown name answers a protocol error (`prompts/get`, -32602) or a tool error (`get_skill`) without any body; `get_skill`'s error lists the active skills' names.

### 5.12 Cookieless and unrouted requests; client address in logs (#696, story 21-7)

A misconfigured MCP client POSTing to `/mcp` 1 200–2 200 times a day (production, November 2026) cost one anonymous `sessions` row per request and pressed the connection pool, behind a misleading `csrf_token_mismatch` log line with no client address. Since v1.28.1:

- **No anonymous row** for `/api/*` (API-key surfaces read no `Session`) nor for an unrouted path (the 404 fallback is registered after the session / CSRF layers and runs none of them).
- **An anonymous row only when the answer uses it** (story 21-7, #702 / #703, decision D9). A request without a `session` cookie — or with one that names no live row (bogus, purged, replayed, an expired authenticated row, a soft-deleted user's; #699, D8) — runs with an **unstored** anonymous session: a session token and a CSRF token drawn in memory, and the `UnstoredSession` marker. After the handler, the resolver reads the bytes of the answer: the row is written, and its cookie (`HttpOnly`, `SameSite=Lax`, `Max-Age` 7 days) set, **only if the answer carries that CSRF token** (anywhere in its body or headers — a page, a fragment holding a form, a failed login page). A redirect, a 304, a JSON answer, an error fragment or a CSRF refusal does not carry it and writes nothing, so a client looping without a usable cookie on `/`, `/login` or `/catalog` costs a row only per page it is actually served — no longer per request of any kind. The decision reads what leaves, not what a template says it did, so **no answer can hand out a token that is not stored**; if the row cannot be written, the page is replaced by the internal-error answer. Kept special cases, each because the byte check does not cover it: `HEAD` never stores (its body is never delivered); an answer whose size is not known up front (a stream — none today) is passed through unread and stores nothing (a streamed page with a token would then meet the refusal below: fail closed); an answer where the handler set its own `session=` cookie (a successful login, #81) keeps it.
- **A state-changing request with an unstored session is refused**, whatever token it sends, with reason `no_session_cookie`: for HTMX the 403 "session expired, reload the page" entry (the page, and any text typed in it, stays), for a plain anonymous form the 303 to `/login`. That covers no cookie (a browser whose cookie reached its Max-Age, #418) and a cookie naming no row alike (#699): no row, no cookie and no rotated token come with the refusal. Recovery is the page view the refusal leads to (the reload, or `/login`), which stores a row like any first visit. `POST /login` stays CSRF-exempt (§ 5.6): a success inserts the authenticated row; a failure answers the login page, which carries its token and therefore stores its anonymous row and cookie (#703), so the page's next form (the language toggle) passes.
- **#37 token rotation** is kept where a row is stored: an answer that stores a fresh row (a long-lived tab whose row was purged, on its next page or fragment that carries the token) also sends `HX-Trigger: csrf-rotated` + `X-CSRF-Token-Rotated`, and `static/js/csrf.js` re-syncs the page's token. An answer that stores nothing rotates nothing; the tab's next action then meets the refusal above.
- **404 before CSRF** for an unrouted path: the fallback sits outside the session / CSRF layers; every routed path, `nest_service` mounts included, keeps the full chain. `/mcp` answers a JSON 404 naming `/api/mcp`.
- **Client address.** CSRF rejections, API-key authentications (success, 401, 403), the MCP guard's protocol-version refusal and the `/mcp` hint log `client` (rmcp's own Host / Origin / body-size refusals and the request timeout do not): the TCP peer, or — only when the peer is listed in `MYBIBLI_TRUSTED_PROXIES` (IPs / CIDRs) — the first untrusted hop of `X-Forwarded-For` read from the right; `X-Real-IP` when `X-Forwarded-For` is absent, or unreadable before any untrusted hop. List only proxies that **set** these headers (Traefik does): a proxy that passes a client's own `X-Real-IP` through would let that client choose the logged address. Unlisted peers' headers are ignored, so a client cannot choose the address logged for it. Trust is decided on the address as read: an IPv4-mapped peer or hop (`::ffff:a.b.c.d`, what a dual-stack listener reports) matches the IPv4 networks as its IPv4 form and every IPv6 network as itself, so `::/0` or `::ffff:0:0/96` cover it (#704) — note that `::/0` makes every IPv6 and IPv4-mapped hop a trusted proxy, so list it only when every such peer really is a proxy that sets the forwarding headers; a plain IPv4 address matches IPv4 networks only, and the logged address is always the IPv4 form. A startup `info` line lists the networks as understood (addresses only). The value feeds logs and the slowdown of failed logins (§ 5.4), never an access decision; an invalid entry in the variable is ignored with a warning (it can only trust fewer proxies).

### 5.13 A backup file is as sensitive as the database (story 19-6, #657)

Admin → Backups writes `mybibli-<instance_id>-<UTC>.tar.gz` (+ `.sha256`) into the operator-mounted `MYBIBLI_BACKUP_DIR`. The file holds every row, Trash included — the users' Argon2 password hashes, the API keys' hashes and the provider keys of the System tab — **except session tokens**: the `sessions` table is dumped empty (`backup::dump::ROWLESS_TABLES`) and `pending_metadata_updates.session_token` is written as `''` (`backup::dump::BLANKED_COLUMNS`, story 19-6 review), because a session token is stored in clear and is a live credential on the running instance. A new column holding one must join that list (the round-trip test checks that no session token of the source appears in `database.sql`). Defences: Admin only + CSRF on the POST; files created with mode `0600` at creation (`OpenOptions::mode`, never widened); temporary files live in the folder and are removed on failure; mybibli never creates the folder nor writes outside it; log lines carry counts and the file name, never row contents. Accepted posture: whoever can read the host folder (or a copy of it) holds an offline copy of those hashes and keys — protecting the folder and its copies is the operator's job (manual, "Backups").  A loaded or restored backup holds no session: everyone signs in again.

Story 19-7 (#657): mybibli now also **deletes** files in that folder on its own — the rotation after each scheduled check and each successful manual backup (`backup::rotation`). It deletes only regular files (`DirEntry::file_type`, links and directories left alone) whose name is an own backup name (`is_backup_name`, a real UTC stamp, **this** instance's id) and their `.sha256` sidecars; never a backup of another instance id, never the newest own backup stamped at or before now, never anything else. What it keeps: every backup of the last 24 hours, then the newest of each of the `backup_retention_days` (1..=365, default 14, Admin → System) most recent days on which a backup was written. It runs under the one-backup-at-a-time guard (`try_lock`: skipped while a backup or a restore holds it) and not at all on a missing or read-only folder. The automatic backups run without a request (no session, no CSRF surface); their interval is an Admin → System setting (Admin + CSRF). The skip rule's fingerprint and the schedule state live in memory only.

Story 19-8 (#657): a backup present in that folder can be **restored** from Admin → Backups (`GET` / `POST /admin/backups/restore/{name}`, `routes/admin_backups_restore.rs`, `services::backup::restore`). It replaces the whole database and the covers. Defences: Admin only (`require_role_with_return`) + CSRF on the POST; `{name}` must match the backup name shape with a real stamp (`listing::parse_backup_name`: no path, no `..`), and the file is opened in the backups folder only, as a regular file (`symlink_metadata`: a link is "not in the folder"). Before anything is touched the file is checked whole (`restore::verify`): its bytes against the `.sha256` sidecar (a missing sidecar is a refusal), every tar member's name against the positive shape `database.sql` first, `covers/<digits>.jpg`…, `manifest.json` last (regular entries only — any other name, a link, a path with `/` or `..` beyond that shape is refused **before any extraction**), every member's SHA-256 and size against the manifest, the format and the manifest's instance id against the name's, the migration level against the ones this binary knows (a newer one is refused). The load re-hashes every member while it streams them and fails (rollback) on a difference. Covers are written only into `COVERS_DIR` (temporary `.tmp-restore-<digits>.jpg`, renamed over), and only `<digits>.jpg` files are deleted there; `.staging/` is left alone. A **safety backup** of the current state is written first (same writer, `0600`), then a journal `.restore-in-progress.json` (`0600`, in the backups folder: backup, safety backup, local instance id) — a restore cut short is put back from the safety backup at the next boot, before the migrations, or the boot stops. While the restore runs every request but `/static/*` and `/health` gets 503 (`middleware::maintenance`); after it the `sessions` table is empty (every backup is rowless there): **everyone is logged out**. The file is opened once with `O_NOFOLLOW` and the load reads the very descriptor the checks read (no re-open by path). A restored file runs its `database.sql` with the application's database rights: whoever can place a file with a valid sidecar and manifest in the folder and get an Admin to restore it controls the whole schema — the folder is as sensitive as the database. Accepted posture: a backup of **another instance** restores its own accounts, password hashes, API keys and provider keys over this one's (the modal says so); only the local `instance_id` is kept. Nothing in this code deletes a backup file — not the restored one, not the safety one, never another instance's.

---

### 5.14 The setup wizard is anonymous only until the first administrator (v1.31.2)

The wizard's page and first step are open to anyone while no active administrator exists; its later steps always require one, signed in. On a fresh install the first browser to reach it creates the account: finish the wizard before exposing the instance. The same goes for a restored backup that holds no active administrator: the wizard then opens over a real library. Once an administrator exists, and until the wizard is completed (404), every wizard handler requires a signed-in administrator, also on installs that never ran it (`MYBIBLI_SKIP_SETUP`, installs older than the wizard). The setup gate is not that protection: it whitelists `/setup*` and stops at the first administrator.

## 6. Cross-reference with issue #17 sub-items

| Sub-item (from #17) | Status | Where |
|---|---|---|
| No CSRF protection on `POST /catalog/scan` (deferred from 1-2) | ✅ **Implemented** | Story 8-2 CSRF synchronizer-token middleware covers every state-changing method, including `POST /catalog/scan`. Test: `forms_include_csrf_token` enforces the hidden input is present on the scan form. |
| `/logout` exposed as GET link (deferred from 7-1) | ✅ **Implemented** | Story 8-2: `GET /logout` returns 405; logout flows through a `POST` form with CSRF token in `nav_bar.html`. Test: `csrf_exempt_routes_frozen` ensures `/logout` is NOT in the allowlist. *(Note: the mobile nav menu logout button is a follow-up tracked as story 10-2.)* |
| Session cookie missing `Secure` flag (CodeQL #10, deferred from 7-3) | ⚠️ **Accepted posture** | See § 5.1. Toggle via `MYBIBLI_COOKIE_SECURE`. Operators running HTTPS MUST set the flag to `true`. |
| `lang` cookie `SameSite=Lax` + no `Secure` flag (deferred from 7-3) | ⚠️ **Accepted posture** | See § 5.2. Same `MYBIBLI_COOKIE_SECURE` toggle. |

---

## 7. Conventions for future PRs

A PR that touches any of the following must:

- `src/middleware/auth.rs` or `csrf.rs` — re-read § 3 and § 4 of this doc and update if the threat surface changes
- `src/services/auth.rs` — update § 4 row "Session rotation on login" if behavior shifts
- The `CSRF_EXEMPT_ROUTES` constant — update § 5.6 with the new entry's rationale
- The cookie attribute set in `auth.rs` or `csrf.rs` — update § 5.1 / § 5.2 if the default changes
- The CSP header in `csrf.rs::csp` — update § 4 "Strict CSP" row
- `src/mcp/` (a new tool, a change to the guard, the Host / Origin / body / timeout settings) or `src/middleware/api_key.rs` — re-read § 5.8 – § 5.11; a new tool states in its description whether it changes the catalog, and a tool that would write catalog data or fetch a URL needs a section here first
- The proposal pages or acceptance (`src/routes/proposals.rs`, `proposal_edit.rs`, `src/services/*_acceptance.rs`, the `proposal_*` templates) — keep § 5.10 true: escaped rendering only (`html_escape` before any modal `body_html`), Librarian+ and CSRF on every route, re-validation under locks before anything is applied

If a PR is adding a brand-new authentication factor (TOTP, WebAuthn, OIDC), this document needs a new section 3.x covering the new attacker surface that factor opens. Don't ship the feature without the doc update.

---

## 8. Open questions / known limitations

- **Session fixation across logout/login on the same browser tab.** Cookie is rotated on login (a fresh session row + token); we have not formally tested that the *pre-login anonymous* session token is invalidated rather than just re-bound. Behavior is correct in practice but the regression test would be welcome.
- **`X-CSRF-Token` header path for fetch() calls.** `static/js/csrf.js` listens on `htmx:configRequest` and injects the token, but a hand-written `fetch()` in future JS will need the same wiring. If we add more `fetch()` call sites, factor the header injection into a small helper.
- **Anonymous-session purge race with active visitor.** The 7-day purge runs daily; an anonymous visitor whose session is exactly at the boundary could lose their CSRF token mid-action. Probability is low and the recovery path (refresh) is trivial; documented here for completeness.
