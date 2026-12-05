# Story 21.7: Anonymous sessions only when used (closes #699, #702, #703, #704)

Status: done

## Story

As the person running the library,
I want a visitor or a probe to create a session row only when the answer needs one,
so that a client looping without cookies cannot grow the sessions table or starve the pool.

## Context

Epic 21 (`_bmad-output/planning-artifacts/epics.md`, Story 21.7), decisions D8, D9, D10, D11, approved by the project lead on 2026-12-05. Read the four issues (`gh issue view 699 702 703 704`), `docs/auth-threat-model.md` (whole document, § 5.12 and the #37 notes in particular — the threat model is mandatory reading before touching `src/middleware/auth.rs`, `src/middleware/csrf.rs`, the `sessions` schema or cookie code), and CLAUDE.md "CSRF synchronizer token (story 8-2)" + "No anonymous row where none can be used (#696)".

What exists (on `main`, after story 21-5 — the test state is `crate::test_state` in `src/` test modules and `tests/common/state.rs` in integration tests; never add a new `AppState { … }` literal, `test_hygiene` refuses it):
- `src/middleware/auth.rs`: `session_resolve_middleware`, `should_skip_session_resolve` (`/api/` skip), `resolve_or_mint` (mints an anonymous row + `Set-Cookie` eagerly on every cookieless GET to a routed path, and on any request whose cookie resolves to nothing), the cookieless non-GET early return (unstored session + `CookielessRequest`).
- `src/middleware/csrf.rs`: refusal paths, `no_session_cookie` log reason, `/login?next=` redirect for the cookieless case, frozen exempt list `[("POST", "/login")]`.
- `routes::not_found::fallback` registered after the layers (runs none of them).
- `src/middleware/client_addr.rs`: `MYBIBLI_TRUSTED_PROXIES` parsing; IPv4-mapped peers canonicalized to IPv4; only IPv6 networks with prefix ≥ 96 converted.

## Decisions (approved, 2026-12-05)

- **D8 (#699):** a state-changing request whose `session` cookie resolves to no row (bogus, purged, replayed) is treated like a cookieless one (#696): no row, no cookie, the "session expired" refusal and `/login?next=`. `POST /login` stays exempt.
- **D9 (#702, #703):** lazy minting — the anonymous row is written only when the response carries the CSRF token or sets the cookie; a redirect, a 304, a JSON or a 404 answer writes none. The three special cases of #696 are kept only where lazy minting does not cover them (each kept one with a comment saying why). A failed login page gets its row and cookie back.
- **D10:** no row-free anonymous token in this epic.
- **D11 (#704):** an IPv4-mapped peer is matched against every trusted IPv6 network as its mapped form as well as against the IPv4 networks; a startup `info` line lists the networks as understood. Nothing visible.
- No new user-visible copy: reuse the existing "session expired" entry. If you find you need new copy, stop and list it as an open question.

## Acceptance Criteria

1. A state-changing request whose cookie resolves to no row mints nothing (no `sessions` row, no `Set-Cookie`) and gets the same refusal as a cookieless one (`no_session_cookie` log reason; the #696 refusal as today for the cookieless case: HTMX gets the 403 "Session expired" entry and the page stays, a plain form gets the 303 to `/login` — no `?next=`, no new copy); `POST /login` stays exempt (a login with a dead cookie still works).
2. A cookieless GET writes its anonymous row only when the response carries the CSRF token (the page embeds it — decide how the middleware learns it: e.g. a response extension set by the base-page render path or a lazily-minted handle the template asks for; prefer a design where "the template read the token" ⇒ "the row is stored", so no page can embed an unstored token) or sets the cookie; a redirect, a 304, a JSON answer or a 404 writes none.
3. A failed `POST /login` (cookieless or dead cookie) answers the login page with a stored row and its `Set-Cookie`, so the next form on that page (language toggle) passes CSRF (#703).
4. The #696 special cases covered by lazy minting are removed; any kept has a comment saying why.
5. `client_addr`: an IPv4-mapped peer matches a broad trusted IPv6 network (`::/0`, `::ffff:0:0/80`) as well as IPv4 networks; a startup `info` line lists the networks as understood (no secrets in it).
6. `docs/auth-threat-model.md` § 5.12 and the #37 notes describe the new behaviour; CLAUDE.md's "No anonymous row where none can be used (#696)" paragraph is updated to match.
7. Tests: unit and router tests counting `sessions` rows for each case (cookieless GET page → 1 row; cookieless GET redirect / 304 / JSON / 404 → 0; dead-cookie POST → 0 + redirect; dead-cookie `POST /login` failed → 1 row + cookie; successful login unchanged); `client_addr` unit tests for `::/0` and `::ffff:0:0/80` with a mapped peer; existing tests (`middleware_emits_csrf_rotated_on_first_visit` and siblings) adapted, each change explained in the record. An E2E case (own spec, e.g. `session-dead-cookie.spec.ts`, own `specIsbn` id if any data) that logs in, replaces its `session` cookie value with a bogus one (or deletes its own row through a purged cookie — whichever is reachable from Playwright without DB access; `context.addCookies` with a random value is fine), submits a state-changing form and checks what each path shows: an HTMX action gets the "session expired" entry (EN/FR matcher) on the page, a plain form lands on the login page. Prefer a form whose submit is a full POST if the HTMX path behaves differently, and cover the HTMX path too if it exists on that page.

## Dev Notes

### Guardrails

- Rule #25 checklist: (a) no secret written — the startup `info` line lists networks only; (b) no clock change (the 7-day purge window is untouched); (c) no threshold; (d) no new accessible name; (e) no URL naming a record.
- `SameSite=Lax`, `HttpOnly`, cookie name `session`, anonymous `Max-Age=7d` unchanged.
- Rule #22: no new `FOR UPDATE`.
- No `cargo fmt`. Station rules (shared machine, mandatory): every heavy command — first build of this worktree, full `cargo test`, `cargo clippy --all-targets`, `./scripts/e2e-reset.sh`, Playwright — as `flock -w 10800 /tmp/station-heavy.lock mem-guard <command>`, one at a time, after `free -g` shows ≥ 8 GB available. `CARGO_TARGET_DIR=/home/gcorbaz/devel/.wt-targets/21-7`. Rust DB tests on 3317 (shared, reuse, never stop or recreate), `DATABASE_URL=mysql://root:root_test@127.0.0.1:3317/mybibli_rust_test`, `SQLX_OFFLINE=true`. E2E stack on 18080, shared: reset and run inside one `flock`, then `docker compose -f tests/e2e/docker-compose.test.yml down -v`. Never touch containers named `kesh-*`, ports 3306/3307 or `kesh_*` databases. Playwright browsers only with `PLAYWRIGHT_SKIP_BROWSER_GC=1`.
- Since this changes the session layer, run the **full** unit suite and the **full** DB integration suite (under the lock) before finishing, and every E2E spec touching login, CSRF, language toggle or session expiry (`grep -l "csrf\|login\|session" tests/e2e/specs -r`), plus the anonymous-session projects.

### Couplings (Rule #24)

- `src/middleware/csrf.rs` / `auth.rs` tests: after 21-5 (merged).
- `docs/auth-threat-model.md`: only this story. The manual: story 21-11.

## Dev Agent Record

### Agent Model Used

Claude Opus 5.5 (`claude-opus-5-5`), Claude Code.

### Design

- **One rule, read from the bytes that leave.** `session_resolve_middleware` resolves the cookie through `resolve_stored` (the old `resolve_or_mint` minus the minting: a live row → `Session`; no row / expired authenticated row / soft-deleted user → `None`, the #41 soft-delete kept). With no cookie, two cookies (anti-shadowing) or a cookie naming no live row, the request goes to `serve_unstored`: a session token and a CSRF token are drawn in memory, the request carries `Session::anonymous_with_token(csrf)` plus the `UnstoredSession` marker (renamed from `CookielessRequest`, it now covers dead cookies too). After the handler, the response body is read (it is always an in-memory body in this app) and searched, with its header values, for that CSRF token. Only if it is there is the row inserted (with that very token) and the `Set-Cookie` (`HttpOnly`, `SameSite=Lax`, `Max-Age` 7 days, unchanged) plus the #37 `csrf-rotated` / `X-CSRF-Token-Rotated` pair appended. No template, handler or extension has to remember anything: "an answer carries the token ⇒ the row is stored" holds for every page, fragment, error page or future surface, because the check is on the output. The token is URL-safe base64, which HTML escaping, JSON and URL encoding leave unchanged, so a byte search finds every embedding.
- **What #702 settles, and what it does not.** Page views still store one row each: a client looping on `/`, `/login` or `/catalog` without a cookie still costs one row per page served (D10: no row-free anonymous token in this epic). Only the answers that are not pages — redirects, 304s, JSON, error fragments, refusals, `HEAD` — are settled.
- **If the row cannot be written**, the answer is replaced by the existing internal-error answer (HTMX fragment, or the minimal page of `non_htmx_error_wrapper` for a direct navigation — its body was factored into `wrap_error_response` for this), with no cookie. Before, a failed insert rendered the page with an unstored token. See open question 3.
- **CSRF**: any state-changing request carrying `UnstoredSession` is refused first, reason `no_session_cookie`, whatever token it sends (it can only know an in-memory one); the refusal bodies carry no token, so they store nothing. `POST /login` stays exempt (list frozen, untouched): a success sets its own cookie (#81 guard → nothing stored), a failure renders the login page, which carries the token → row + cookie (#703).
- **Special cases of #696**: the cookieless non-GET early return and `persists_nothing_without_cookie` are gone (lazy minting covers them: a refused request carries no token). Kept, each with a comment: the `/api/*`, `/health` and static skips (no session at all), the 404 fallback after the layers, `HEAD` (its body is never delivered: storing for it would be a row per probe), a body of unknown size (a stream — none today — is not read and stores nothing: fail closed), a handler's own `session=` cookie.
- **#704 (D11)**: `TrustedProxies::contains` now checks an address both as read and canonical, so a mapped peer or `X-Forwarded-For` hop matches the IPv6 networks as itself and the IPv4 networks as IPv4; a plain IPv4 address still matches IPv4 networks only (literal reading of D11). The answer is always the canonical form. `parse_hop` returns the raw address; `resolve` canonicalizes what it returns. The existing startup `info` line now carries `networks = "<list>"` (`TrustedProxies::describe`, addresses only, "none" when empty).
- Rule #22: no `FOR UPDATE`; no schema change, no `query!` change.

### Gates

- `cargo clippy --all-targets -- -D warnings`: clean (0 warnings).
- `cargo test --lib`: 2062 passed, 0 failed, 1 ignored.
- `cargo test --test integration` (full DB suite, port 3317): 1094 passed, 0 failed.
- `cargo sqlx prepare --check`: not needed (no `query!` changed; tests use runtime `query_scalar`).
- `npx tsc --noEmit`: clean. `waitForTimeout` grep gate: clean.
- E2E: the **whole** suite rather than a selection (the change touches every first page view), on a fresh stack built from this branch (`e2e-reset.sh`, stamp `74d1a6c8…-dirty`, port 18080), `CI=true --workers=2`, every project (chromium, instance-settings, instance-session-timeout, instance-cover-check, instance-restore, instance-epic19-smoke): 526 passed, 2 skipped (pre-existing `test.skip`: csp-headers report-only, setup-wizard smoke), 0 failed, 0 flaky, 3.8 min. Includes the new spec (3 tests), `security/csrf.spec.ts`, `language-toggle`, `login-smoke`, `session-inactivity-timeout`.

### Tests changed and why

- `middleware::auth` — the four #41 resolver tests now call `resolve_stored`: the stale rows are still soft-deleted, but no replacement row is minted (asserted by counting live anonymous rows; the migrations' seeded dev row is authenticated and left out of the count). `middleware_emits_csrf_rotated_on_first_visit`: its test route answered a bare `"ok"`, which under D9 stores nothing; the route now renders a page embedding the session token, and the test also checks the cookie attributes and that the stored row holds the embedded token. `middleware_does_not_rotate_when_session_is_reused`: same router, now also checks no cookie and one row. Removed `persists_nothing_without_cookie_for_state_changing_requests` (function removed). New: `response_carries_token_reads_body_and_headers`, `resolver_returns_nothing_for_an_unknown_token`, `a_cookieless_get_without_the_token_stores_nothing` (plain / redirect / 304 / JSON / 404 → 0 rows), `a_cookieless_head_stores_nothing`, `a_dead_cookie_on_a_page_view_stores_a_fresh_row`, `a_page_whose_row_cannot_be_stored_is_not_served` (pool closed → 500 minimal page, no cookie, no token).
- `middleware::csrf` — new `an_unstored_session_is_refused_except_on_login` (HTMX 403 + `no_session_cookie` log, plain form 303 `/login`, `/login` exempt).
- `middleware::client_addr` — new `a_broad_ipv6_network_matches_ipv4_mapped_peers` (`::/0`, `::ffff:0:0/80`, `::ffff:0:0/96`; IPv4 network still matches; plain IPv4 peer not matched by `::/0`), `mapped_hops_behind_a_broad_ipv6_network_are_walked`, `describe_lists_the_networks_as_understood`.
- `tests/cookieless_requests.rs` — `two_session_cookies_are_not_treated_as_cookieless` became `two_session_cookies_are_refused_like_a_cookieless_request`: two cookies are now an unstored session (D8), so no row and no cookie (before: a minted row, then the same refusal). New: `a_dead_cookie_post_is_refused_without_a_session_row` (HTMX 403 "Session expired" + plain 303 `/login`, 0 rows, no cookie), `a_soft_deleted_row_cookie_post_is_refused_without_a_new_row`, `a_failed_login_page_gets_its_row_and_cookie` (cookieless and dead cookie: +1 row, cookie, page token = stored token, the language toggle then passes), `a_dead_cookie_login_still_signs_in`, `cookieless_redirects_and_errors_store_no_row` (`/borrowers`, `/admin` redirects, unknown title 404), `a_dead_cookie_page_view_gets_a_fresh_row_and_the_rotated_token`. Unchanged and still green: cookieless page view → 1 row, cookieless login → only the authenticated row.
- E2E `tests/e2e/specs/security/session-dead-cookie.spec.ts` (spec id `SK`): logs in, replaces the `session` cookie with a random value (`context.addCookies`); (1) HTMX scan on `/catalog` → "Session expired / Session expirée" entry, page kept, cookie untouched; (2) the sidebar's plain logout form → lands on `/login`, which replaced the dead cookie, and signing in from it works; (3) a failed login with a dead cookie and with no cookie → the login page's language toggle changes the language (#703).

### Divergences

- AC1 / AC7 name a refusal "to `/login?next=`" and an E2E landing "on the login page with the session expired entry". Today's cookieless refusal — which D8 says to reuse, and the AC says "as today" — has no `?next=` (hotfix-696 D3: review passes 1–3 tried `/login?next=` and pass 4 removed it for losing typed text, dropping `no-store` and letting a cross-site `Referer` choose `next=`), and the "session expired" entry exists only on the HTMX path (403 on the page); a plain form gets the 303 to `/login`, which shows no entry. I kept the existing refusal exactly and the E2E checks each path for what it really shows. No new copy.

### Decisions on the open questions (project lead, 2026-12-05)

Approved as implemented: (1) the refusal stays the #696 one — no `?next=`, no new copy; HTMX shows "Session expired", a plain form lands on `/login` (AC1 / AC7 wording corrected above); (2) D11 read strictly: only IPv4-mapped addresses are matched against IPv6 networks; (3) a row that cannot be stored → the internal-error answer; (4) a tab whose row was purged gets "session expired, reload" on its next action.

### Open questions (as raised; settled above)

1. Should a plain-form refusal for an unstored session land on `/login?next=…` and/or show the "session expired" entry on the login page (AC wording)? That is new behaviour (and, for the entry, possibly new copy); not implemented.
2. D11 literal reading: only an address that *is* IPv4-mapped matches IPv6 networks; a native IPv4 peer on an IPv4-only listener is not matched by `::/0`. Confirm this is the intended reading.
3. A failed row insert now replaces the page with the existing internal-error answer (to keep "an embedded token is always a stored one" unconditional); before, the page was served with an unstored token whose forms were then refused. Confirm.
4. A long-lived tab whose row was purged: an HTMX fragment that does not carry a token no longer re-mints and rotates (before 21-7 every request did); the tab's next action meets the "session expired, reload" refusal, which is what D8 describes. Noted for the record.

### Completion Notes List

- Review pass 1 (no Medium+), Lows applied: a `warn!` when an unsized `text/html` body passes the resolver unread, and a sentence in the `src/routes/mod.rs` layer comment (no compression / body-wrapping layer inside the session resolver); `response_carries_token` uses `memchr::memmem` (`memchr = "2.8.3"` declared, the version already in Cargo.lock); stale `resolve_or_mint` / "minted on first hit" references fixed; § 5.12 says what `::/0` trusts; the #702 note above states that page views still store one row each. Gates after the Lows: clippy `--all-targets -D warnings` clean; `cargo test --lib -- middleware::auth middleware::client_addr` 62 passed; `cargo test --test integration -- cookieless_requests::` 13 passed.

- Implemented D8–D11 as above; CSRF exempt list unchanged (`[("POST", "/login")]`); cookie attributes unchanged; threat model § 4 (new row) and § 5.12 rewritten; CLAUDE.md "No anonymous row where none can be used" paragraph and the client-address sentence updated; `static/js/csrf.js` comment updated (no behaviour change).

### File List

- `src/middleware/auth.rs`
- `src/middleware/csrf.rs`
- `src/middleware/client_addr.rs`
- `src/middleware/non_htmx_error_wrapper.rs`
- `static/js/csrf.js`
- `tests/cookieless_requests.rs`
- `tests/e2e/specs/security/session-dead-cookie.spec.ts` (new)
- `docs/auth-threat-model.md`
- `CLAUDE.md`
- `_bmad-output/implementation-artifacts/21-7-anonymous-sessions-when-used.md`
- `_bmad-output/implementation-artifacts/sprint-status.yaml`
