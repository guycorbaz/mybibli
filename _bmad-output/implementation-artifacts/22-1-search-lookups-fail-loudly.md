# Story 22.1: Search lookups fail loudly

Status: ready-for-dev

Closes #517 (`priority:P1`). Epic 22, first story, alone (Rule #27: P1 first).

## Story

As a librarian or an agent,
I want a search that hits a lookup error to say so,
so that I never act on a partial result (no genre, no author, `volume_count: 0`).

## Acceptance Criteria

1. `SearchService::enrich_title` (`src/services/search.rs:48`) returns `Result<SearchResult, AppError>`; its five lookups (genre name, primary contributor, volume count, added dates, tome memberships) propagate their error with `?` — no `unwrap_or_else(… default)` remains in it.
2. Its four callers propagate the error: the `#<id>` arm (`:188`), the V-code arm (`:204`), the ISBN arm (`:260`) of `SearchService::search`, and the exact-identifier loop of `search_catalog` (`:356`). The text path (`active_search`) already propagates; nothing else changes.
3. The answer to a lookup error is each surface's usual error, with no new copy: web home search (`routes/home.rs`) → the `AppError` entry; API v1 (`routes/api_v1.rs`) → its error body; MCP `search_titles` / `list_titles_without_cover` → `ToolError::Internal` (through their existing `AppError` mapping).
4. Missing data is still not an error: a trashed genre reads `""`, a title without credits `None`, a title without volumes `0` — those lookups already answer `Ok` (they use `fetch_optional` / `COUNT(*)`), so behaviour is unchanged for them.
5. A DB test (`#[sqlx::test(migrations = "./migrations")]`) forces a lookup error on the exact paths and asserts `Err`, not a partial item: create a title with an ISBN, then make one lookup fail (e.g. `RENAME TABLE contributor_roles TO contributor_roles_gone` in the test's own fresh database), then `SearchService::search` by that ISBN and by its V-code, and `search_catalog` by the ISBN, are `Err`. A second test asserts the missing-data cases of AC 4 still give a full item.
6. Gates: `cargo clippy -- -D warnings`, `cargo test` for the touched modules, the new DB tests, `cargo sqlx prepare --check` (no query change expected). The existing search E2E specs stay green (run in the full local suite before push).

## Tasks / Subtasks

- [ ] Make `enrich_title` fallible (AC 1)
- [ ] Propagate at the four call sites (AC 2)
- [ ] Check the three surfaces map the error as stated (AC 3) — read only; change nothing unless a surface swallows it
- [ ] DB tests (AC 5) in a new `tests/search_lookup_errors.rs`, declared in `tests/integration.rs` (`every_test_file_is_declared`); use `crate::common`
- [ ] Gates (AC 6)

## Dev Notes

- **No visible decision.** No new copy, no new behaviour for healthy data (Rule #25 checklist: (a)–(e) not touched). The only visible change: a genuine DB error during an exact hit now shows the generic error instead of a half-empty row.
- **Why the change is safe:** every lookup returns `Ok` for absent data:
  - `GenreModel::find_name_by_id` (`src/models/genre.rs:22`) — `fetch_optional` + `unwrap_or_default`;
  - `ContributorModel::get_primary_contributor` (`src/models/contributor.rs:513`) — `fetch_optional`;
  - `VolumeModel::count_by_title` (`src/models/volume.rs:369`) — `COUNT(*)`;
  - `date_added::find_title_added` (`src/models/date_added.rs:94`) — `Option`;
  - `TitleTomeModel::memberships` (`src/models/title_tome.rs:90`) — `Option<Option<String>>`.
  An `Err` from them is a real database failure (pool timeout, statement error).
- **Pool timeouts:** errors are already `AppError` built with `From<sqlx::Error>`, so a `PoolTimedOut` is counted by the watch panel (story 19-5) — keep using `?`, never build `AppError::Database(e)` by hand.
- **E2E (Rule #3):** a DB failure cannot be provoked from the browser on the shared stack; the DB test is the regression test, and the existing search specs (`tests/e2e/specs/journeys/` search, title-id, ISBN specs) prove healthy behaviour is unchanged. Stated here so the review does not ask for an E2E case.
- Test helpers: `tests/common/` (shared state builder since story 21-5); title + volume creation through the services or the existing helpers used by `tests/search_isbn10.rs` / `tests/title_id_search.rs`.
- Rule #12: `search.rs` is well under 2000 lines.

### References

- Issue #517 (code review of story 11-7, PR #515).
- Epic 22, D1 — `_bmad-output/planning-artifacts/epics.md` § Epic 22.
- `CLAUDE.md` — error handling (`AppError`), production watching (story 19-5).

## Dev Agent Record

### Agent Model Used

### Debug Log References

### Completion Notes List

### File List
