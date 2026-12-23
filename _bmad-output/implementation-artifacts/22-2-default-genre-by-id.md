# Story 22.2: The default genre is found by its id

Status: done

Closes #788 (`priority:P1`, filed by KoenR3). Epic 22, line 22.2 → 22.6 → 22.7.

## Story

As the person running the library,
I want to rename the default genre into my library's language,
so that a scan never creates a second "Non classé" and the uncategorized filter stays true.

## Acceptance Criteria

1. **Migration** `migrations/20261223100000_settings_default_genre_id.sql` writes `settings.default_genre_id` = the id of the live genre named exactly "Non classé" (`name COLLATE utf8mb4_bin = 'Non classé'`, positive shape, Rule #20); when there is none, no row is written. `genres.name` is UNIQUE, so there is at most one such row. Idempotent (`ON DUPLICATE KEY UPDATE setting_key = setting_key`).
2. **Lookup** — `TitleService::find_default_genre_id` moves to a new `src/services/default_genre.rs` (`DefaultGenreService::id(pool)`; `TitleService::find_default_genre_id` may stay as a one-line delegate if that keeps call sites small). It reads `default_genre_id` joined to a **live** genre (`g.deleted_at IS NULL`). When the setting is absent, unparsable, or names a missing or trashed genre, it:
   - computes the name `t!("genre.default_name", locale = <instance default language>)` (the `default_language` setting, read from the DB — the function has no `AppState`);
   - creates that genre (`GenreModel::create`: a trashed namesake is reactivated); if a **live** genre already holds that exact name, it adopts that genre (D2 clarification below);
   - records its id with an upsert (`INSERT … ON DUPLICATE KEY UPDATE setting_value = VALUES(setting_value), version = version + 1`), logs one `warn` (`genre_id`, `name`), and returns it.
   It never matches the seeded French name again.
3. **Callers** — `create_from_isbn`, `create_from_code` (`services/title.rs`), `?filter=uncategorized` (`routes/home.rs:358`) and the edit form's `genre_id == 0` (`routes/titles.rs:793`) use the new lookup. While the setting names a live genre none of them writes a genre row.
4. **Home chips** — the genre chip list hides the default genre **by id** (`routes/home.rs:470`), whatever its name. Comments naming "Non classé" are updated.
5. **Admin → Reference data → Genres** —
   - the default genre's row shows the badge `admin.reference_data.genre_default_badge`;
   - every other live genre's row shows a "Make default" button (`admin.reference_data.genre_make_default`, accessible name `…_make_default_aria`, which starts with the visible label — WCAG 2.5.3, unit test `starts_with`);
   - `POST /admin/reference-data/genres/{id}/make-default` (Admin, CSRF, form field `setting_version`) writes the setting through `services::admin_system::save_setting` (version-guarded); a stale version → `error.reference_data.version_mismatch` (existing copy); an unknown or trashed genre → `error.reference_data.not_found`; success re-renders the genres list (`#admin-ref-genres-list`) and appends the feedback `admin.reference_data.genre_made_default` (success entry). No title changes genre.
   - New handlers live in a new `src/routes/admin_genre_default.rs` (Rule #12: `admin_reference_data.rs` is at 1569 lines).
6. **Delete refused** — the × on the default row stays (so the refusal is visible): `GET …/genres/{id}/delete-modal` for the default genre answers the refusal `admin.reference_data.genre_default_delete_refused` as a `Conflict` (FeedbackEntry in `#feedback-list`, no modal), and `POST …/genres/{id}/delete` refuses the same way (race: the genre became default after the modal opened). Refused even when the genre is unused.
7. **Cleanup** — `DEFAULT_GENRE_NAME` and its pinning test (`services/title.rs:906`) are removed; no Rust code names "Non classé" outside the migration, the seed and the `fr` locale.
8. **Locales** — the approved keys in en / fr / de / it (epic 22 § Approved copy, *22.2 Default genre*); `cargo test --test integration locale_parity::` passes.
9. **DB tests** (`tests/default_genre.rs`, declared in `tests/integration.rs`):
   - migration shape: the setting row exists on a fresh migrated DB and names the "Non classé" genre;
   - rename the default, then `create_from_isbn` → the title gets the renamed genre, genre count unchanged;
   - rename, then the uncategorized filter path (`DefaultGenreService::id`) → no new row;
   - setting naming a trashed genre → one genre created, named in the default language (set `default_language` to `en` → "Uncategorized"), setting updated, a second call returns the same id;
   - setting absent and a live genre already named "Uncategorized" → that genre is adopted, no new row;
   - make-default: stale version refused, success moves the setting;
   - delete of the default refused when unused; delete of another unused genre still works.
10. **Route / unit tests**: the home chip filter by id (renamed default hidden, other genres shown); the make-default route (Admin only: Librarian 403, Anonymous redirect; CSRF); the delete-modal refusal.
11. **E2E** (`tests/e2e/specs/journeys/admin-default-genre.spec.ts`, own `specIsbn` id, own `VCODE_BLOCKS` entry if it creates volumes), in its **own Playwright project chained after the others** (it renames the instance's default genre, which every other worker's scans see — like `admin-system-settings`): `loginAs("admin")` → Admin → Reference data → Genres: rename the default genre (spec-unique name) → scan a new ISBN on `/catalog` → the title page shows the renamed genre → "Make default" on a genre the spec created → the badge moves → open the delete of the (new) default: the refusal text is visible (Rule #3) → restore: make the original genre default again and rename it back to its original name, and delete the spec's genre (`afterAll`, even on failure). i18n-aware matchers (EN + FR).
12. Gates: `cargo clippy --all-targets -- -D warnings`, the touched unit + DB tests, `cargo sqlx prepare --check --workspace -- --all-targets` (regenerate `.sqlx/` if a `query!` changes), `npx tsc --noEmit`, the flake grep gate, the new spec under `CI=true npx playwright test --workers=2 --no-deps <spec>` and the genre / catalog specs.

## Tasks / Subtasks

- [x] Migration (AC 1)
- [x] `services/default_genre.rs` + callers + chip filter (AC 2–4)
- [x] Admin badge, make-default route, delete refusal (AC 5–6)
- [x] Remove `DEFAULT_GENRE_NAME` (AC 7)
- [x] Locale keys, four files (AC 8)
- [x] DB, route and unit tests (AC 9–10)
- [x] E2E spec + Playwright project (AC 11)
- [x] Gates (AC 12)

## Dev Notes

### Decisions (epic 22, approved 2026-12-23)

- D2, D3, D4 — `_bmad-output/planning-artifacts/epics.md` § Epic 22. Approved copy: § *22.2 Default genre* (four locales).
- **D2 clarification (development, invisible to a library that never lost its default):** in the recovery path only (setting absent or pointing at a gone genre), a **live** genre already holding the exact localized default name is adopted instead of failing on the UNIQUE index. It is the one place a name is read, once, and the id is recorded at once. A visible decision is not changed: the library ends with one default genre either way.
- Rule #25 checklist: (a) no secret written; (b) no clock; (c) no threshold; (d) "Make default: “X”" starts with "Make default" (unit test); (e) no new URL naming a record outside the Admin-only route.

### What to know about the code

- `find_default_genre_id` today: `src/services/title.rs:372-413` (by name; reactivate; insert). Callers: `title.rs:132`, `:210`; `routes/home.rs:358`; `routes/titles.rs:793`. Chip filter: `routes/home.rs:470-474`.
- `GenreModel` (`src/models/genre.rs`): `create` reactivates a trashed namesake (`CreateOutcome::{Created, Reactivated}`), `Conflict(CONFLICT_NAME_TAKEN)` for a live one; `delete_if_unused`; `list_all`; `find_by_id`.
- Settings K/V: `settings (setting_key PK, setting_value TEXT, version, deleted_at)`; `services::admin_system::save_setting(executor, key, value, expected_version)` (version-guarded UPDATE, `check_update_result`). `AppSettings::load_from_db` ignores unknown keys (`src/config.rs:827`), so `default_genre_id` needs no cache entry: it is read from the DB on each use (the four callers already hit the DB). Do **not** add it to `routes/admin_system.rs::fetch_setting_rows` (it is not a System-tab setting).
- Reference-data panel: `src/routes/admin_reference_data.rs` (`RefRowDisplay`, `AdminRefGenreRow`, `AdminRefGenresList`, `Section::Genres`, `in_use_conflict`), templates `templates/fragments/admin_ref_genre_row.html`, `admin_ref_genres_list.html`. Admin handlers start with `session.require_role_with_return(Role::Admin, …)?`. Delete modal = Pattern B in `#admin-modal-slot`.
- Errors: propagate `AppError` with `?` — `AppError::IntoResponse` renders a FeedbackEntry retargeted to `#feedback-list` (and `mybibli.js` shows it for 4xx).
- The setting value is a decimal id string; parse with `u64::from_str`, any other text reads as absent.
- Backups dump `settings` with every row, so a restore brings `default_genre_id` back with its genres.
- CSP: no inline script/style; HTMX `hx-post` with CSRF via `csrf.js`; forms carry `_csrf_token`.

### E2E notes

- A spec changing instance-wide state runs in its own project chained after the others (`tests/e2e/playwright.config.ts`, see `admin-system-settings`); run alone with `npx playwright test --no-deps <spec>`.
- Selectors by id: give the badge and the button stable ids (`#admin-ref-genres-default-badge`, `#admin-ref-genres-make-default-{id}`).
- Modal clicks through `confirmAdminModal(page)` (`helpers/modal.ts`) if a confirm is involved; `expectHtmxProcessed` before typing into swapped content.

### References

- Issue #788 (steps, cause, call sites — verified 2026-12-23); reply posted on #788.
- `CLAUDE.md` — Reference data CRUD pattern (story 8-4), System settings pattern (story 8-5), Accessible names, E2E Test Patterns.

## Dev Agent Record

### Agent Model Used

Claude Opus 5.5 (claude-opus-5-5)

### Debug Log References

- `cargo test --test integration -- default_genre:: locale_parity:: title_default_genre::` — 15 passed.
- `cargo test --lib -- templates_audit default_genre admin_reference_data` — 42 passed.
- `cargo clippy --all-targets -- -D warnings` clean; `cargo sqlx prepare --check` clean (dynamic queries only).
- E2E (stack on 18080): `admin-default-genre.spec.ts` (`--no-deps`, `--retries=0`) green, default restored afterwards (checked in the DB); `admin-reference-data.spec.ts`, `title-edit-no-metadata.spec.ts` green. `npx tsc --noEmit` and the grep gates clean.

### Completion Notes List

- `services/default_genre.rs`: `DefaultGenreService::{recorded, id}`, `parse_genre_id` (digits only), recovery (create / reactivate / adopt a live namesake, record, `warn`). `TitleService::find_default_genre_id` delegates.
- Home chips hide the default by id; `DEFAULT_GENRE_NAME` and its test removed.
- Admin: badge / "Make default" on genre rows (`GenreDefaultDisplay` in `RefRowDisplay`, filled for genres only); `routes/admin_genre_default.rs` (`POST …/make-default`, version-guarded through `save_setting`, stale → `version_mismatch`); delete-modal and delete refuse the default (`Conflict`, D4 copy).
- `tests/title_default_genre.rs` (#203) still passes: the seeded language is `fr`, so recovery recreates "Non classé"; a note says so.
- E2E: new project `instance-default-genre`, chained after `instance-session-timeout`, before `instance-cover-check`.

### File List

- `migrations/20261223100000_settings_default_genre_id.sql` — new.
- `src/services/default_genre.rs` — new; `src/services/mod.rs`.
- `src/services/title.rs` — delegate, constant and its test removed.
- `src/routes/home.rs` — chip filter by id, comments.
- `src/routes/titles.rs` — comment.
- `src/routes/admin_reference_data.rs` — default display, refusal, helpers made `pub(crate)`.
- `src/routes/admin_genre_default.rs` — new; `src/routes/mod.rs` — module + route.
- `templates/fragments/admin_ref_genre_row.html` — badge / button.
- `locales/{en,fr,de,it}.yml` — `genre.default_name`, `admin.reference_data.genre_*`.
- `tests/default_genre.rs` — new; `tests/integration.rs`; `tests/title_default_genre.rs` — note.
- `tests/e2e/specs/journeys/admin-default-genre.spec.ts` — new; `tests/e2e/playwright.config.ts` — project.

## Senior Developer Review (AI)

### Pass 1 — 2026-12-23 (Blind Hunter, Edge Case Hunter, Acceptance Auditor)

No High. Copy and DE / IT lines checked word for word against the approved table: no finding.

Fixed:
- [Medium] "Make default" and a delete could cross: the delete's default check ran outside its transaction. Now `GenreModel::delete_if_unused` reads the setting after its `FOR UPDATE` on the genre row and answers `GenreDeleteOutcome::IsDefault`; "Make default" share-locks the genre row by primary key before writing the setting, in one transaction (Rule #22). Lock-scope test `a_make_default_lock_does_not_block_another_genre`; model test `the_model_refuses_to_delete_the_default_genre`.
- [Medium] Focus lost after "Make default" (Rule #21): the button and the badge carry the same id (`admin-ref-genres-default-control-{id}`, badge `tabindex="-1"`), so htmx puts focus back on the badge that replaced the button; the E2E asserts `toBeFocused()`.
- [Medium] E2E clean-up: `afterAll` now deletes the spec's genre too (checked in the DB after a run).
- [Medium] Route tests: anonymous → 303 `/login…`, wrong CSRF token → 403 (`make_default_needs_a_session_and_a_csrf_token`).
- [Low] The default language is read through `AppSettings::load_from_db` (no second list of locales, Rule #1); recovery re-reads the setting before recording, so an admin's choice made meanwhile wins; the delete modal and delete record a missing default first (`current_default_genre`); import and module order; `tests/title_default_genre.rs` header wording.

Dismissed:
- The migration picks the re-created "Non classé" on an instance that already hit #788 / writes nothing on a renamed default — D2 as approved (no guessing; "Make default" repairs it), stated in the reply to the reporter.
- E2E renames the genre by request — renaming is story 8-4's flow, covered by `admin-reference-data.spec.ts`; the story's own steps (scan, Make default, refusal) go through the UI.
- Success feedback replaces `#feedback-list` — same as every sibling reference-data handler.
- "Make default" on the current default bumps the version — harmless (the button is not offered there).
- An anonymous home GET can recover the default — only when it is missing, as the old self-heal did.

Noted for the project lead:
- D3 said "a conflict reuses the existing settings conflict copy"; the story uses `error.reference_data.version_mismatch` ("Your change was not saved: another administrator changed this entry meanwhile. Reload the page, then make your change again.") rather than `error.admin_system.version_mismatch` ("Settings were modified by another admin — reload and retry"): the panel is Reference data and the first follows the error-message guide.

### Pass 2 — 2026-12-23 (same three layers)

No High. DE / IT lines checked again: no finding.

Fixed:
- [Medium] Recovery could overwrite a "Make default" committed between its check and its write: `record` is now guarded by the setting row's version read at the start of the recovery (`INSERT IGNORE` when there was no row, `UPDATE … WHERE version = ?` otherwise); when it loses, the recorded default wins.
- [Low] The migration compares bytes (`CAST(name AS BINARY)`), so it does not depend on the column's character set (an external MariaDB defaulting to latin1 / utf8mb3 would have refused `COLLATE utf8mb4_bin`).
- [Low] The delete check parses the setting with `parse_genre_id`, like every reader; one constant for the key (`models::genre::DEFAULT_GENRE_SETTING`).
- [Low] Tests: `the_migration_writes_nothing_without_the_exact_seeded_name` (renamed, case and accent variants, then exact); the uncategorized filter lists the renamed default's title; the delete test uses the real version and checks the genre is unused; the control assertions no longer depend on template whitespace; the E2E clean-up checks its delete answer.
- [Low] The module docs say why the recreated genre's name is localized while reference data is never translated (NFR41).

Dismissed / accepted:
- GET pages that can run the recovery, the migration's choice on damaged installs — decided in pass 1.
- "Make default" refused by its own page after a recovery in between — only when the default went missing between the panel render (which recovers) and the click; the admin reloads.
- Recovery does not lock the genre it records (a delete of that genre at the same instant leaves the setting on a trashed genre, recovered on the next read) — rare, self-healing.
- No `admin_audit` row for a default change — System settings saves write none either; the change is logged (`info`).
- The badge takes focus but is not in the Tab order — it replaces the button the user activated; the next Tab moves on from the row.

Noted for the project lead:
- The epic's E2E line says "refusal next to the row"; the story (AC 6) shows it as an entry in the feedback list, as every reference-data refusal does (the Delete × opens no modal for the default).

### Pass 3 — 2026-12-23 (same three layers)

No High, no new Medium: the story is clean (Rule #6). DE / IT lines checked again: no finding. The Medium items the blind layer re-raised (renamed default before the upgrade, GET pages that can recover) are the decisions of pass 1.

Fixed (Low):
- A soft-deleted `default_genre_id` row (no code writes one) would have made recovery fail on every scan: recovery now reads the row live or not and revives it (`a_soft_deleted_setting_row_is_revived`).
- The migration converts the column to utf8mb4 before the exact comparison (`CONVERT(name USING utf8mb4) COLLATE utf8mb4_bin`): the pass-2 byte comparison still depended on the column's character set.
- The home page no longer fails when the default cannot be recovered: the chip list then hides nothing and logs a `warn`.
- `templates/pages/home.html` comment no longer names "Non classé".

Accepted: no retry when an adopted namesake vanishes between the conflict and the lookup (a delete at the same instant; the next request recovers); "Make default" on the current default; no audit row; the settings reload in recovery (only when the default is missing); two extra reads per home page; no concurrency test of the same-genre race (the lock order is checked by the lock-scope test and by reading).

## Project lead's answers (Rule #25) — 2026-12-23

- Conflict copy of "Make default": `error.reference_data.version_mismatch` (the Reference data panel's copy) is kept instead of D3's settings copy — approved.
- Refusal to delete the default genre: shown in the feedback list, as every reference-data refusal, not next to the row — approved.
