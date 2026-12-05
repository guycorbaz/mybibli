# Story 21.5: One test state, and no test reading another test's database (closes #757, #758, #697)

Status: review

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

Claude Opus 5.5 (`claude-opus-5-5`), Claude Code dev agent.

### Debug Log References

- `cargo clippy --all-targets -- -D warnings` (`SQLX_OFFLINE=true`): clean (after `cargo fix` removed the imports the deleted copies left unused — import lines only, no reformatting).
- Full test build `--no-run` (line-tables-only, 1 job), then `cargo test --no-fail-fast` against `mybibli-rust-test-db` on port 3317:
  - `src/lib.rs` unit tests: **2053 passed, 0 failed, 1 ignored** (2054 test attributes under `src/`, same as on `main`).
  - `src/main.rs`: 0 tests.
  - `tests/integration.rs`: **1087 passed, 0 failed** — `main` has 1084 test attributes under `tests/`; the +3 are the new `test_hygiene` tests. No count differs otherwise, so no comparison run on the unchanged code was needed.
- Follow-up (four `src/` copies): `cargo clippy --all-targets -- -D warnings` clean; `cargo test --lib -- routes::auth:: middleware::locale:: middleware::auth:: middleware::csrf:: routes::title_lifecycle::` **103 passed, 0 failed**; `cargo test --test integration test_hygiene::` **4 passed** (integration total now 1088: the 1087 above + `app_state_is_built_in_one_place_per_side`).
- Negative check (then reverted): with the old `PROCESSLIST` query put back and a `20261126120000` literal added, `every_information_schema_query_names_its_database` failed naming `tests/api_key_revocation_lock_scope.rs:176` and `no_test_names_the_newest_migration_by_hand` failed naming the file.

### Completion Notes List

**AC1 — #697, one test state.**
- `tests/common/state.rs`: `state_with_pool(pool)` (the one literal for the integration tests; default settings, empty provider registry, covers `/tmp`, wizard inactive without bypass, no-op log reloader, default backup config) and the `StateExt` trait with `with_covers_dir(dir)` and `with_setup_gate(gate)`. `tests/common/mcp.rs` re-exports `state_with_pool` (its callers — `common::mcp::state_with_pool`, `use common::mcp::*` — are unchanged) and `router_with_covers` now uses `with_covers_dir`.
- `src/lib.rs`: `#[cfg(test)] pub(crate) fn test_state(pool)` next to `AppState`; `src/middleware/csrf.rs` and `src/routes/title_lifecycle.rs` call `crate::test_state` (their copies were identical to it).
- 27 copies removed under `tests/`. `grep -rE "fn (state_with_pool|build_state)\b" tests src` shows only `tests/common/state.rs`.
- Per-call-site differences turned into a `with_*`:
  - covers dir `/tmp/mybibli-test-covers` instead of `/tmp` → `.with_covers_dir(WEB_TEST_COVERS_DIR)` (constant in `common/state.rs`) at every call site of the 16 web-fragment files: `admin_api_keys_delete`, `admin_refdata_hx_trigger`, `admin_trash_modal_lifecycle`, `admin_trash_restore`, `admin_user_deactivate_modal`, `audit_list_non_empty`, `borrower_delete_modal`, `connection_lost_overlay`, `contextual_help_tooltips`, `contributor_delete_modal`, `keyboard_shortcuts_cheat_sheet`, `navbar_hamburger`, `navbar_role_visibility`, `return_loan_modal`, `role_gating`, `series_delete_modal`;
  - `setup_wizard`: gate `{ active: true, bypass_via_env: false }` → `.with_setup_gate(WIZARD_ACTIVE)` at its 9 call sites;
  - `home_scan_redirect`: gate `{ active: false, bypass_via_env: true }` → `.with_setup_gate(ENV_BYPASS)`;
  - the 9 other files (`admin_system_integration`, `api_key_propose_scope`, `api_v1_auth`, `api_v1_patch_titles`, `csrf_integration`, `saved_searches_integration`, `scan_title_context`, `scan_undo_integration`, `session_cookie_collision`) were identical to the shared builder: no `with_*`.
- Follow-up (lead decision, same story): the four other `AppState` literals in `src/` test modules now call `crate::test_state` too — `src/routes/auth.rs` (`language_tests::build_app` and the `/login` router of the cookie test, which passes `pool.clone()`), `src/middleware/locale.rs::test_state` (removed, 5 call sites), `src/middleware/auth.rs::build_test_state` (removed, 5 call sites). All four were identical to `test_state`: no per-test adjustment.
- Guard against new copies: `tests/test_hygiene.rs::app_state_is_built_in_one_place_per_side` reads every `.rs` file under `src/` and `tests/` (comments and string literals skipped) and allows an `AppState { … }` literal only in `src/main.rs` (the binary), `src/lib.rs` (`test_state`) and `tests/common/state.rs` (`state_with_pool`), one each. It covers any function name, unlike the `fn (state_with_pool|build_state)` grep.

**AC2 — #757.** `tests/test_hygiene.rs::every_information_schema_query_names_its_database` lexes every `.rs` file under `tests/` (comments skipped; normal, byte and raw string literals read) and requires each literal containing `information_schema.` to carry one of `TABLE_SCHEMA = DATABASE()`, `TABLE_SCHEMA = ?`, `CONSTRAINT_SCHEMA = DATABASE()`, `DB = DATABASE()` (lowercased, blanks collapsed). The exception list `INFORMATION_SCHEMA_EXCEPTIONS` (file, fragment, reason) is empty. The one offender was `tests/api_key_revocation_lock_scope.rs:176` (`AND DB = DATABASE()` added); the other places listed in the story already had a filter. A unit test pins the lexer.

**AC3 — #758, design.** The older database is **built, not undone**. `an_older_backup_is_brought_up_to_date_by_the_migrations` creates a second database on the same server (random name, dropped afterwards even on panic, as `backup_round_trip` does), runs on it every migration of `mybibli::db::MIGRATOR` up to the one before the newest (a `sqlx::migrate::Migrator` over the filtered list), adds this instance's id and a title, and writes the backup from it. The restore then runs through the admin modal and POST as before. It asserts: manifest level = that older level, the modal says "mise à jour", the restore answers 200, `_sqlx_migrations` holds exactly every migration of the binary, the schema (columns, index entries, foreign keys read from `information_schema`, filtered on `DATABASE()`) equals the schema of the freshly migrated database captured before the restore, and the older database's title is there.
Why: no version and no undo step is written in the test, so a new migration only moves the level (the proof then covers that migration); the effect check is generic (schema equality instead of one known column), so it also proves a data-less migration ran (its row) and every DDL one built the current schema. Rejected: a table of undo steps (hand maintenance at each migration) and pinning `20261126120000` while deleting the later rows (non-idempotent later migrations would fail on re-run). Cost: the older database's DDL comes from the current migration files, which is what an older release ran.
`no_test_names_the_newest_migration_by_hand` (grep check) fails when any `tests/**/*.rs` names the newest version (read from `MIGRATOR`) in code or a string literal; comments are not read.

**AC4.** Clippy clean; unit 2053 passed / 1 ignored; integration 1087 passed (see Debug Log).

### File List

- `src/lib.rs` (`#[cfg(test)] test_state`)
- `src/middleware/csrf.rs`, `src/routes/title_lifecycle.rs`, `src/routes/auth.rs`, `src/middleware/locale.rs`, `src/middleware/auth.rs` (test modules use `crate::test_state`)
- `tests/common/state.rs` (new), `tests/common/mod.rs`, `tests/common/mcp.rs`
- `tests/test_hygiene.rs` (new), `tests/integration.rs`
- `tests/backup_restore.rs` (#758), `tests/api_key_revocation_lock_scope.rs` (#757)
- `tests/{admin_api_keys_delete,admin_refdata_hx_trigger,admin_system_integration,admin_trash_modal_lifecycle,admin_trash_restore,admin_user_deactivate_modal,api_key_propose_scope,api_v1_auth,api_v1_patch_titles,audit_list_non_empty,borrower_delete_modal,connection_lost_overlay,contextual_help_tooltips,contributor_delete_modal,csrf_integration,home_scan_redirect,keyboard_shortcuts_cheat_sheet,navbar_hamburger,navbar_role_visibility,return_loan_modal,role_gating,saved_searches_integration,scan_title_context,scan_undo_integration,series_delete_modal,session_cookie_collision,setup_wizard}.rs`
- `_bmad-output/implementation-artifacts/sprint-status.yaml`, this story file

### Review pass 1 (2026-12-05)

Independent reviewer: one High-if-CI finding — the older database was created with a hard-coded `utf8mb4_unicode_ci` while the CI MariaDB service may default to another collation, which `schema_of` compares. Fixed: the older database takes the test database's `@@character_set_database` / `@@collation_database`. Low fixed: the lexer skipped an escaped quote char literal wrongly (`'\''`); now skips the escaped character, with a lexer test case. Other Lows (blind spots of the three hygiene checks, `schema_of` scope) deferred to https://github.com/guycorbaz/mybibli/issues/767. Gates after the fixes: `test_hygiene::` + `backup_restore::an_older` 5 passed.
