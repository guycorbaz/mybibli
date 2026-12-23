# Story 22.4: Contributor races, the remaining items (closes #722)

Status: review

## Story

As the maintainer,
I want the 19-3 review's deferred items fixed or pinned,
So that simultaneous credits and restores cannot link to a trashed contributor or lock more than they should.

Epic 22, decision D6, Rule #22. Files: `models/contributor.rs`, `services/trash.rs`, `tasks/metadata_fetch.rs`, `services/metadata_acceptance.rs`, `services/contributor.rs`, `services/metadata_proposals.rs`, `services/proposal_edit.rs`. Disjoint from 22-3 (Rule #24).

## Acceptance Criteria

1. **Item 2.** `ContributorModel::find_or_create_in`: the name read is followed by a re-read by primary key `LOCK IN SHARE MODE`; a contributor trashed meanwhile is not returned — the insert path runs and a live contributor is created.
2. **Item 3.** Both Trash restore `UPDATE`s start from the primary key (`FORCE INDEX (PRIMARY)`): without it the plan is a range on `idx_*_deleted_at` (EXPLAIN on `borrowers`). Lock-scope test: a held restore does not block the restore of another trashed row of the same table.
3. **Item 4.** The contributor name limit is **255 characters**, as `contributors.name VARCHAR(255)` (utf8mb4) counts them (`MAX_CONTRIBUTOR_NAME_CHARS`): the background author fetch, the title-page add and the agent's metadata proposal accept a 255-character accented name whole; nothing is truncated; 256 is refused. The byte-limit variant `FieldProblem::TooLongBytes` and its key `proposals.edit_error_too_long_bytes` go (the character limit's existing copy applies). No visible copy changes: the web refusal already said "255 characters".
4. **Item 6.** Lock-scope test: a new name's live-key insert, held uncommitted, does not block the insert of a name in another gap of the key.
5. **Item 7.** The background author fetch retries once on a deadlock (SQLSTATE 40001).
6. **Item 8.** A metadata acceptance whose credit was added by hand since its snapshot (same contributor, same role: `DUPLICATE_CONTRIBUTOR_ROLE`) lists it as already present instead of failing.
7. **Items 1, 5, 9** — no code: item 1 waits for the duplicate merge (#591); item 5 for the database engine question (MariaDB ≥ 11.6, `innodb_snapshot_isolation`); item 9 — the backfill ran once at boot (quadratic, seconds for a few thousand contributors), and an applied migration cannot be edited (sqlx checksums), so the note goes in the closing comment. Named item by item in a closing comment on #722 before the merge (epic 21 retro C1).

## Dev Agent Record

- `ContributorModel::live_locked_in` (PK, share lock) shared by the fast path and the post-insert read.
- Tests `tests/contributor_races.rs`: `a_find_or_create_never_returns_a_contributor_trashed_meanwhile`, `a_trash_restore_does_not_lock_other_trashed_rows`, `a_new_name_insert_does_not_lock_a_name_in_another_gap`, `a_contributor_name_is_limited_in_characters`; `metadata_proposals` unit test now expects `TooLongChars`.
- Item 8 has no race test: the interleaving (a credit committed after the acceptance's snapshot read of the credits) is not reachable through the routes without a hook; the mapping is a single `match` on the existing error.
- No E2E: no visible behaviour changes (Rule #3 covers features and bug fixes users see; the races are DB-level and covered by integration tests).
