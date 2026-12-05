# Story 21.7: Anonymous sessions only when used (closes #699, #702, #703, #704)

Status: ready-for-dev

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

1. A state-changing request whose cookie resolves to no row mints nothing (no `sessions` row, no `Set-Cookie`) and gets the same refusal as a cookieless one (`no_session_cookie` log reason, 303/HX-Redirect to `/login?next=` as today for the cookieless case); `POST /login` stays exempt (a login with a dead cookie still works).
2. A cookieless GET writes its anonymous row only when the response carries the CSRF token (the page embeds it — decide how the middleware learns it: e.g. a response extension set by the base-page render path or a lazily-minted handle the template asks for; prefer a design where "the template read the token" ⇒ "the row is stored", so no page can embed an unstored token) or sets the cookie; a redirect, a 304, a JSON answer or a 404 writes none.
3. A failed `POST /login` (cookieless or dead cookie) answers the login page with a stored row and its `Set-Cookie`, so the next form on that page (language toggle) passes CSRF (#703).
4. The #696 special cases covered by lazy minting are removed; any kept has a comment saying why.
5. `client_addr`: an IPv4-mapped peer matches a broad trusted IPv6 network (`::/0`, `::ffff:0:0/80`) as well as IPv4 networks; a startup `info` line lists the networks as understood (no secrets in it).
6. `docs/auth-threat-model.md` § 5.12 and the #37 notes describe the new behaviour; CLAUDE.md's "No anonymous row where none can be used (#696)" paragraph is updated to match.
7. Tests: unit and router tests counting `sessions` rows for each case (cookieless GET page → 1 row; cookieless GET redirect / 304 / JSON / 404 → 0; dead-cookie POST → 0 + redirect; dead-cookie `POST /login` failed → 1 row + cookie; successful login unchanged); `client_addr` unit tests for `::/0` and `::ffff:0:0/80` with a mapped peer; existing tests (`middleware_emits_csrf_rotated_on_first_visit` and siblings) adapted, each change explained in the record. An E2E case (own spec, e.g. `session-dead-cookie.spec.ts`, own `specIsbn` id if any data) that logs in, replaces its `session` cookie value with a bogus one (or deletes its own row through a purged cookie — whichever is reachable from Playwright without DB access; `context.addCookies` with a random value is fine), submits a state-changing form and checks it lands on the login page with the "session expired" entry (EN/FR matcher). Prefer a form whose submit is a full POST if the HTMX path behaves differently, and cover the HTMX path too if it exists on that page.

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

### Completion Notes List

### File List
