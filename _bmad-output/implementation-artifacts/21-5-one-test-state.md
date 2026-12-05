# Story 21.5: One test state, and no test reading another test's database (closes #757, #758, #697)

Status: ready-for-dev

## Story

As the maintainer,
I want tests that build the application one way and cannot be broken by another test or another epic's migration,
so that a red test points at real code.

## Context

Epic 21 (`_bmad-output/planning-artifacts/epics.md`, Story 21.5), epic 19 retrospective actions A2 (#757) and A3 (#758), Rule #1 (#697). Pure test refactor: no production behaviour changes, no user-visible decision (Rule #25 n/a).

What exists (read on `main` at `5eb8ace`):
- **#697** — the `mybibli::AppState` literal is copied under `state_with_pool` / `build_state` in 27 files under `tests/` (`grep -lE "fn (state_with_pool|build_state)\b" tests/*.rs`) and two `src/` test modules (`src/middleware/csrf.rs`, `src/routes/title_lifecycle.rs`). A shared one exists: `tests/common/mcp.rs::state_with_pool` (+ `router(pool)`, `router_with_covers`). Since #717 every `tests/*.rs` file is a module of `tests/integration.rs` (`autotests = false`): use `crate::common`, never `mod common;`.
- **#757** — `information_schema` queries without a database filter: `tests/api_key_revocation_lock_scope.rs:176` (`PROCESSLIST` without `DB = DATABASE()`); also check `tests/proposals_service.rs:999`, `tests/common/backup.rs:108/116`, `tests/backup_restore.rs:228`, `tests/contributor_live_name.rs:200`, `tests/admin_audit_fk_set_null.rs:21/38`, `tests/seed_drift.rs:47` — each needs a database filter (`DATABASE()`, `TABLE_SCHEMA = ?`, `DB =`) unless it already has one.
- **#758** — `tests/backup_restore.rs::an_older_backup_is_brought_up_to_date_by_the_migrations` names the newest migration by hand (`const NEWEST: i64 = 20261126120000`) and asserts it equals `mybibli::db::newest_known_migration()`, so every new migration breaks it (that is what 20-4 did to 19-8's test).

## Acceptance Criteria

1. **#697** — one builder in `tests/common/` (e.g. `tests/common/state.rs`, re-exported where `mcp.rs` callers expect it), with small `with_*` adjustments for per-test variations (covers dir, settings, …) as `router_with_covers` already does; and one `#[cfg(test)] pub(crate) fn test_state(pool)` next to `AppState` in `src/lib.rs` for the two `src/` modules. No other copy remains (`grep -rE "fn (state_with_pool|build_state)\b" tests src` shows only the shared ones). Every caller keeps exactly the state it had: when a copy differed from the shared builder (a setting, a covers dir, a flag), the difference becomes an explicit `with_*` at that call site — list each such difference in the Dev Agent Record.
2. **#757** — a test (in the spirit of `every_test_file_is_declared`) reads every file under `tests/` and fails on an `information_schema` query without a database filter (`DATABASE()`, `TABLE_SCHEMA = ?` / `TABLE_SCHEMA = DATABASE()`, `DB = DATABASE()`); the existing offenders are fixed, starting with `tests/api_key_revocation_lock_scope.rs:176` (`AND DB = DATABASE()`). Keep the check simple and positive (the query text within the same string literal / statement must contain one of the accepted filters); a deliberate exception needs a named allowlist entry with its reason (empty at the start if possible).
3. **#758** — no test names "the newest migration" by hand. The test must keep proving that an older backup is brought up to date by the migrations, and must not break when another story adds a migration. Possible shape (choose and justify in the record): pick a migration by a stable, explicit property rather than "newest" (e.g. the migration whose effect the test removes is named once, and the test no longer asserts it is the newest — instead it removes that migration's row and effect **and the rows of every later migration only if their effects are idempotent / absent**), or derive the version from `sqlx::migrate!("./migrations")` and keep a small table of known undo steps that fails with a clear message only when the newest migration has no undo step **and** cannot be skipped. If no design keeps the proof without hand-maintenance, stop and report the options instead of weakening the test. A cheap grep check refusing a hard-coded "newest" migration version in `tests/` is welcome.
4. No test changes behaviour: the full unit suite and the full DB integration suite are green (numbers in the record); `cargo clippy --all-targets -- -D warnings` clean.

## Dev Notes

### Guardrails

- Refactor only; no change under `src/` except the `#[cfg(test)]` builder and the two modules using it.
- No `cargo fmt` (it reformats the whole repository): write in the surrounding style.
- Station rules (shared machine): every heavy command — first build of this worktree, full `cargo test`, `cargo clippy --all-targets` — as `flock -w 10800 /tmp/station-heavy.lock mem-guard <command>`, one at a time, after `free -g` shows ≥ 8 GB available. `CARGO_TARGET_DIR=/home/gcorbaz/devel/.wt-targets/21-5`. Full test build: `CARGO_PROFILE_DEV_DEBUG=line-tables-only CARGO_PROFILE_TEST_DEBUG=line-tables-only CARGO_BUILD_JOBS=1 … cargo test --no-fail-fast --no-run`, then the run. Rust DB tests on port 3317: `MYBIBLI_RUST_TEST_DB_PORT=3317 docker compose -f tests/docker-compose.rust-test.yml up -d` (container `mybibli-rust-test-db`; another story may already have started it — reuse it), `DATABASE_URL=mysql://root:root_test@127.0.0.1:3317/mybibli_rust_test`, `SQLX_OFFLINE=true`. No E2E stack needed (and do not touch it: another story uses port 18080). Never touch containers named `kesh-*`, ports 3306/3307 or `kesh_*` databases.

### Couplings (Rule #24)

- Story 21-7 (sessions) edits `src/middleware/csrf.rs` and `auth.rs` tests after this story; story 21-2 (in development in parallel) may add a test file that builds a state: whichever merges second rebases onto the shared builder.

### References

- #697, #757, #758; `_bmad-output/implementation-artifacts/epic-19-retro-2026-11-27.md` (A2, A3).

## Dev Agent Record

### Agent Model Used

### Debug Log References

### Completion Notes List

### File List
