# Story 21.2: The purge takes the cover files with it (closes #744, #756, #752)

Status: review

## Story

As the person running the library,
I want purged titles to leave no cover file behind, and the cover check to say exactly what it saw,
so that the covers folder stays in step with the database without repairs.

## Context

Epic 21, decisions D2, D3, D4 and the copy of `admin.covers.next_id_unreadable`, all approved by the project lead on 2026-12-05 (`_bmad-output/planning-artifacts/epics.md`, Epic 21). Issues: #744 (CR, scheduled by the epic 19 retro Q2), #756 (Low), #752 (two Lows of story 19-9).

What exists (read on `main` at `13b9b22`):
- **Purge** — `src/services/auto_purge.rs::AutoPurgeService::run_purge(pool)`: for each table of `PURGE_DELETION_ORDER` (`titles` is one of them), batches of `DELETE FROM {table} WHERE deleted_at IS NOT NULL AND deleted_at < NOW() - INTERVAL 30 DAY LIMIT {DELETE_BATCH_SIZE}`, one transaction per batch, then `record_purge_audit` (one `admin_audit` row, per-table counts). Callers: `src/main.rs` (startup purge, before the HTTP listener and before `AppState` exists) and `src/tasks/auto_purge_scheduler.rs` (scheduled; has the state; holds the maintenance gate while it runs).
- **Trash permanent delete** — `POST /admin/trash/{table}/{id}/permanent-delete` → `src/routes/admin.rs::admin_trash_permanent_delete` → `services::trash::TrashService::permanent_delete(pool, table, id, version)`, then an `admin_audit` row `permanent_delete_from_trash`.
- **Cover files** — `<COVERS_DIR>/<id>.jpg`. The own-file shape is `services::cover_consistency::own_cover_id(name)` (exactly `format!("{id}.jpg")`, id ≥ 1, no leading zero). The cover repair of 19-9 removes orphan files in `cover_consistency.rs` (around line 770–830): `spawn_blocking`, re-check right before `remove_file`, counts `deleted` / `skipped` / `failed`.
- **Backup guard** — `AppState.backup: BackupConfig` (`src/services/backup/mod.rs`) has `guard: Arc<tokio::sync::Mutex<()>>`, held for the whole backup write and the rotation; the cover repair takes it with `try_lock_owned` (busy → refused). The backup lists the covers with `backup::covers::list_covers(&covers_dir)` (`mod.rs` around lines 424 and 489) after the database dump (`backup/dump.rs`: `START TRANSACTION WITH CONSISTENT SNAPSHOT, READ ONLY` on a dedicated connection).
- **Cover check** — `services::cover_consistency::next_title_id(pool) -> Option<u64>` (`AUTO_INCREMENT` of `titles`); `never_given(orphans, next_title_id)` counts every orphan as "never given" when it is `None` (fail safe), and the route `src/routes/admin_covers.rs` shows the "another database" line for that count.

## Decisions (approved by the project lead, 2026-12-05 — epic 21)

- **D2 — the purge removes the cover file of each title it hard-deletes**, on the three paths (scheduled purge, startup purge, Trash permanent delete):
  - own shape only (Rule #20): the path `<COVERS_DIR>/<id>.jpg` for the purged id, removed only when `symlink_metadata` says it is a regular file (never a link, a directory, `.staging/`, any other name);
  - after the commit of the batch / delete that removed the row (a rollback removes nothing);
  - never while the backup guard is held: `try_lock` the guard; held → skip every removal of this run, `info` log with the count; the cover check of 19-9 lists those files afterwards;
  - a file already absent is not an error (the title had no cover); a failed removal logs `warn` and never fails the purge;
  - counted in the audit: the purge's `admin_audit` details gain `covers_removed`, `covers_skipped` (guard held), `covers_failed`; the Trash's `permanent_delete_from_trash` details gain `cover_file`: `"removed" | "none" | "skipped" | "failed"`.
- **D3 — a backup archives only covers of titles its snapshot knows.** Read `SELECT MAX(id) FROM titles` (all rows, Trash included — the dump keeps the Trash) **inside** the dump's consistent-snapshot transaction; the covers listing then keeps only `<id>.jpg` with `id <= max` (no title → no cover archived). A cover downloaded during the backup belongs to a title created after the snapshot (id > max), so it goes into the next backup. Archive format and manifest unchanged. (After a restore, `AUTO_INCREMENT` is at least max + 1, so the 19-9 wrong-database guard no longer meets such a file.)
- **D4 — the cover check says what it could not read.** When `next_title_id` is `None`, the result shows the line `admin.covers.next_id_unreadable` (with `count` = the orphans it blocks) instead of the "another database" line; the block itself stays (fail safe). A repair interrupted by an error (the generic error path of the repair task / route) refreshes `#admin-covers-result` with the counts reached (the same counts the audit row already records) instead of leaving the pre-repair list on screen.
- **Copy (EN / FR approved; DE / IT to translate here, reviewed in the PR):**

  | Key | EN | FR |
  |---|---|---|
  | `admin.covers.next_id_unreadable` | mybibli could not read the database’s next title number, so it cannot tell whether these %{count} files belong to this library. No repair is offered. Run the check again; if this persists, look at the application log. | mybibli n’a pas pu lire le prochain numéro de titre de la base : il ne peut donc pas savoir si ces %{count} fichiers appartiennent à cette bibliothèque. Aucune réparation n’est proposée. Relancez la vérification ; si le problème persiste, consultez le journal de l’application. |

## Acceptance Criteria

1. Purge (scheduled and startup): a title purged with a cover file `<id>.jpg` (regular file) loses the file after its batch commits; a title purged without a file changes nothing; a link named `<id>.jpg`, a directory, a `.staging/` entry and any other name are never removed; `admin_audit` details carry the three counts.
2. The purged ids are known without a second locking read: use MariaDB's `DELETE … LIMIT n RETURNING id` for the `titles` batches (MariaDB 10.11 supports `RETURNING` on single-table `DELETE` with `LIMIT`); other tables keep their statement. No new `FOR UPDATE` (Rule #22).
3. Startup purge: it runs before `AppState` exists; give `run_purge` what it needs (covers dir + the backup guard, or an `Option` of them) — at startup no backup can be running, so a fresh guard is fine; the covers dir comes from the same config `main.rs` already reads for `COVERS_DIR`.
4. Guard held → nothing removed, counted `covers_skipped`, one `info` line; a removal error → `covers_failed`, one `warn` per file, purge result unchanged.
5. Trash permanent delete of a title removes its cover file the same way (after the delete commits, same guard rule), and records `cover_file` in its audit row; permanent delete of any other table touches no file.
6. Backup (D3): covers above the snapshot's `MAX(id)` are left out of the archive; `tests/backup_round_trip.rs` still passes; a new DB test writes a title + cover, starts a backup whose snapshot predates a second title + cover (or calls the listing filter with a max), and shows only the first cover archived. Keep the filter a pure function (unit-tested) applied to `CoverList`.
7. Cover check (D4): unit test of the result rendering with `next_title_id = None` shows the new line, not the "another database" line; the error path of a repair refreshes the result with the counts reached (unit or route test).
8. Tests: unit tests for the shape filter / guard skip / counts; DB tests (`#[sqlx::test]`, see CLAUDE.md "DB-backed integration tests" — one test binary, declare new files in `tests/integration.rs`) for each purge path removing the file and a rollback / failed batch keeping it; an E2E case (new spec, its own `specIsbn` id and `VCODE_BLOCKS` entry if it needs V-codes) that creates a title with a cover (the mock metadata server serves covers), moves it to the Trash, permanently deletes it, then gets 404 on `/covers/<id>.jpg`. Click every modal Confirm after `expectHtmxProcessed` (CLAUDE.md, HTMX wait strategies).
9. Locales: the new key in `locales/{en,fr,de,it}.yml` (block `admin.covers`); `cargo test --test integration locale_parity::` passes; `touch src/lib.rs` before building after a locale change.
10. CLAUDE.md "Cover consistency (story 19-9)" paragraph: drop "The purge still leaves cover files behind (#744, D13)" and describe the new rule in one or two sentences; mention the D3 filter in the Backups paragraph.

## Dev Notes

### Guardrails

- Positive shape only (Rule #20); never follow a link; never touch `.staging/`.
- Clocks (Rule #6 / #25 b): nothing new — the purge keeps its `NOW() - INTERVAL 30 DAY`.
- `crate::services::maintenance::write_permit()`: the scheduled purge already runs inside the maintenance gate; do not add a second gate, but do not remove files once a restore has started (check `write_permit()` before removing, like the cover repair does).
- No `cargo fmt` (it reformats the whole repository): write in the surrounding style.
- Station rules (shared machine): every heavy command — first build of this worktree, full `cargo test`, `cargo clippy --all-targets`, `./scripts/e2e-reset.sh`, Playwright — as `flock -w 10800 /tmp/station-heavy.lock mem-guard <command>`, one at a time, after `free -g` shows ≥ 8 GB available. Use `CARGO_TARGET_DIR=/home/gcorbaz/devel/.wt-targets/21-2` (never under /tmp). For the full test build: `CARGO_PROFILE_DEV_DEBUG=line-tables-only CARGO_PROFILE_TEST_DEBUG=line-tables-only CARGO_BUILD_JOBS=1 … cargo test --no-fail-fast --no-run`, then run. Rust DB tests on port 3317: `MYBIBLI_RUST_TEST_DB_PORT=3317 docker compose -f tests/docker-compose.rust-test.yml up -d` (container `mybibli-rust-test-db`), `DATABASE_URL=mysql://root:root_test@127.0.0.1:3317/mybibli_rust_test`, `SQLX_OFFLINE=true`. E2E stack on port 18080 (`E2E_HOST_PORT=18080 ./scripts/e2e-reset.sh`, `BASE_URL=http://localhost:18080`). Never touch containers named `kesh-*`, ports 3306/3307 or `kesh_*` databases. Bring the E2E stack down with `docker compose -f tests/e2e/docker-compose.test.yml down -v` when done.
- Run `cargo sqlx prepare` (offline cache) if a `query!` macro is added or changed, and commit `.sqlx/`.

### Couplings (Rule #24)

- Only this story touches `src/services/backup/`, `auto_purge.rs`, `cover_consistency.rs`, `admin_covers.rs` and the Trash permanent delete. Locale block `admin.covers` only.

### References

- #744, #756, #752; `_bmad-output/implementation-artifacts/19-9-cover-database-consistency.md`; `_bmad-output/implementation-artifacts/epic-19-retro-2026-11-27.md`.

## Dev Agent Record

### Agent Model Used

Claude Opus 5.5 (claude-opus-5-5), dev agent, 2026-12-05.

### Debug Log References

- `SQLX_OFFLINE=true cargo clippy --all-targets -- -D warnings`: clean (first run: one `useless_vec` in the new test, fixed in 5de02397).
- `cargo test --lib -- purge_covers auto_purge admin_covers cover_consistency backup:: routes::admin`: 179 passed, 0 failed.
- `cargo test --test integration -- purge_covers:: backup_round_trip:: backup_restore:: backup_write:: backup_schedule:: backup_rotation:: backup_restore_maintenance:: cover_consistency:: locale_parity:: admin_trash mcp_skills:: users_in_allowed_tables:: expected_tomes:: admin_audit_fk_set_null::` (MariaDB on 3317): 142 passed, 0 failed (first run: 6 failures, all expected consequences of D2–D4 on fixtures, see notes).
- `cargo test --test integration -- purge_covers:: every_test_file_is_declared` after the clippy fix: 8 passed, 0 failed.
- No `query!` macro added or changed: `.sqlx/` untouched, no `cargo sqlx prepare` needed.
- `cd tests/e2e && npx tsc --noEmit`: clean. Flake grep gate: clean.
- E2E on a fresh stack (image built `--no-cache`, then `E2E_HOST_PORT=18080 ./scripts/e2e-reset.sh`): `CI=true npx playwright test --workers=2 --no-deps purge-removes-cover admin-permanent-delete admin-cover-check` → 6 passed, 0 flaky. Stack brought down with `down -v`.

### Completion Notes List

- **D2 / AC1–AC5** — new `src/services/purge_covers.rs`: `CoverRemoval` (covers dir + backup guard), `remove_covers` / `remove_cover` (guard `try_lock`, held → all `skipped` + one `info`; `write_permit()` per chunk of 200; `<id>.jpg` path built and round-tripped through `own_cover_id`; removed only when `symlink_metadata` says regular file; absent = none; error = `warn` + `failed`). `run_purge(pool, Option<&CoverRemoval>)`: the `titles` batches use `DELETE … LIMIT n RETURNING CAST(id AS SIGNED)`, files removed after the batch commit; `PurgeStats.covers`; audit gains `covers_removed` / `covers_skipped` / `covers_failed`. Startup (`main.rs`) passes `CoverRemoval::of_backup(&backup)` — the backup config already exists before the purge, so its own (free) guard is used rather than a fresh one. The scheduler gets the backup guard and now runs `run_purge` inside `maintenance::scoped`, so `write_permit()` refuses removals once a restore asks for the gate (no second gate: the admission it already held is unchanged). Trash permanent delete: `purge_covers::after_permanent_delete` (titles only) after the delete committed, `cover_file` added by `with_cover_file`. No new `FOR UPDATE`.
- **D3 / AC6** — `dump::DumpStats.max_title_id` read with `SELECT CAST(MAX(id) AS SIGNED) FROM titles` inside the consistent snapshot; `backup::covers::known_to_snapshot(list, max)` (pure) keeps `<id>.jpg` with `id <= max`, counts the rest in `CoverList.after_snapshot` (not in the manifest; format unchanged), applied in the writer and in the skip-rule probe (same covers fingerprinted as archived).
- **D4 / AC7** — `another_database_line` shows `admin.covers.next_id_unreadable` when `next_title_id` is `None` (block kept). `RepairError::Interrupted(RepairDone, AppError)`: the route answers 200 into `#admin-covers-result` with an error entry = existing `error.internal` line + `done_text` (counts reached), then the refreshed check and status line; the modal closes like on success. No new copy beyond the approved key (the error sentence reuses `error.internal`).
- **AC9** — key in en/fr (approved copy) and de/it (translated here, to review in the PR).
- **AC10** — CLAUDE.md Cover-consistency paragraph and Backups paragraph updated.
- **Fixtures changed because of D3** (covers of ids no title had): `backup_round_trip` (title id 42 added to the seed, plus a `43.jpg` left out), `backup_write` (`AUTO_INCREMENT = 17`, an `18.jpg` left out), `backup_schedule` (cover named after a seeded title), `backup_restore` (rollback cover named after the title it belongs to). `cover_consistency::an_error_midway…` now expects the D4 answer (200, counts, refreshed list) instead of a 5xx.
- **E2E** — new `purge-removes-cover.spec.ts` (`specIsbn("PG", 1)`, no V-code) in its own project `instance-purge-cover` (after `instance-cover-check`, before `instance-restore`): parallel specs write backups, which would make the removal `skipped`. `purgeTitleFromTrash` moved into `helpers/catalog.ts` (filters the Trash on Titles first). `admin-cover-check.spec.ts` relied on D13 (purge leaves the file): it now puts its orphan back with `docker exec e2e-mybibli-1 cp …` (the pattern of `similar-titles.spec.ts`).
- **Not done, for the lead:** the manual still says the purge leaves cover files behind and describes the #756 after-restore case (`docs/manual/en/07-backup-restore.tex` ~l. 466–470, 514–519, 536–541; fr ~l. 530 and the matching paragraphs) — out of this story's ACs, probably story 21-11.

### File List

- CLAUDE.md
- locales/en.yml, locales/fr.yml, locales/de.yml, locales/it.yml
- src/main.rs
- src/routes/admin.rs
- src/routes/admin_covers.rs
- src/services/auto_purge.rs
- src/services/backup/covers.rs
- src/services/backup/dump.rs
- src/services/backup/mod.rs
- src/services/cover_consistency.rs
- src/services/mod.rs
- src/services/purge_covers.rs (new)
- src/tasks/auto_purge_scheduler.rs
- tests/purge_covers.rs (new), tests/integration.rs
- tests/backup_restore.rs, tests/backup_round_trip.rs, tests/backup_schedule.rs, tests/backup_write.rs, tests/cover_consistency.rs
- tests/admin_audit_fk_set_null.rs, tests/expected_tomes.rs, tests/mcp_skills.rs, tests/users_in_allowed_tables.rs (`run_purge(&pool, None)`)
- tests/e2e/helpers/catalog.ts, tests/e2e/playwright.config.ts
- tests/e2e/specs/journeys/purge-removes-cover.spec.ts (new), tests/e2e/specs/journeys/admin-cover-check.spec.ts
- _bmad-output/implementation-artifacts/sprint-status.yaml

### Review pass 1 (2026-12-05)

Independent reviewer: no Medium or High. Fixed: the purge spec turns automatic backups off for its run (a scheduled check holding the guard would make the removal `skipped` — a clock-dependent flake, Rule #6); the Italian line's apostrophe; the refused-removal unit test reports a skip under root. Copy (Rule #25): the interrupted-repair line no longer joins `error.internal` and the "Covers repaired" line — new key `admin.covers.repair.interrupted`, EN/FR approved by the project lead on 2026-12-05 ("The repair stopped on an error, written to the application log. Before it stopped: … Run the check again to see what is left to repair."), DE/IT translated. Accepted, not changed: while the purge holds the backup guard for a few milliseconds, "Back up now" answers "already running" (as the 19-9 repair and the rotation already do); the purge removes `<id>.jpg` even if another title's address names it (no application path writes such an address). Gates: clippy clean; `routes::admin_covers` 12 passed; `cover_consistency::` + `locale_parity::` 19 passed; `purge_covers` unit 8 passed; E2E `purge-removes-cover` passed.
