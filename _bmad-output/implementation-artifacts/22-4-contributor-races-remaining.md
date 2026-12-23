# Story 22.4: Contributor races, the remaining items (closes #722)

Status: done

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
- Item 8 has no race test: the acceptance reads the credits with `lock_credits_in` (`FOR UPDATE`, story 11-18), so a hand add committed before is seen and one after waits — the 1062 the new `match` catches is already prevented; the mapping (only a duplicate on `uq_title_contributor_role`) is defence in depth.
- Item 7 has no test: a three-way insert deadlock around a rollback cannot be set up reliably; the retry covers SQLSTATE 40001 only and the credit insert is idempotent (`INSERT IGNORE`).
- No E2E: no copy changes; the only visible effect is a refusal lifted (accented names of 128–255 characters, wrongly refused before) — covered by `a_contributor_name_is_limited_in_characters`; the races are DB-level and covered by integration tests.

## Senior Developer Review (AI)

### Pass 1 — 2026-12-23 (Blind Hunter, Edge Case Hunter, Acceptance Auditor)

No High. DE / IT: the removed key is gone from the four files; the kept web refusal already says "255 Zeichen" / "255 caratteri".

Fixed:
- [Medium] The locked re-read checked "still live" but not "still this name": a contributor renamed meanwhile could be credited under the old name. It now re-reads `id` **and** `name` (column collation) and creates the name otherwise (`a_find_or_create_never_returns_a_contributor_renamed_meanwhile`).
- [Medium] The MCP `propose_title_metadata` description still said "255 bytes": now "255 characters".
- [Medium / Low] Item 8: only a duplicate on `uq_title_contributor_role` reads as "already present" (`duplicate_on`, 1062 + key name), not any duplicate; the record says why the race is already prevented by `lock_credits_in`.
- [Low] The 256-character refusal is asserted as `BadRequest`; the proposal unit test pins 255 accented characters (510 bytes) and its comment; item 7's missing test is named.

Dismissed / accepted:
- `FORCE INDEX (PRIMARY)` a no-op — EXPLAIN of the unhinted restore `UPDATE` on `borrowers` gives `type: range, key: idx_borrowers_deleted_at`; the hint makes it the primary key. The lock test passes with or without the hint on three rows (the runtime plan differs from EXPLAIN on an empty table): it pins the scope, it does not discriminate.
- Item 2 on autocommit paths (title-page add, background fetch): the share lock ends with the statement, so a delete can still land between the find-or-create and the credit insert — named in the closing comment; the acceptance holds it to its commit.
- A just-trashed author recreated by the background fetch — the same as a fetch running just after the delete; before, the credit pointed at the trashed row.
- `maxlength="255"` counts UTF-16 units: names outside the BMP only; accepted.
- The timing-based waits in the tests (same idiom as `contributor_live_name.rs`); the item 6 test covers two gaps only (same-gap waits are the documented next-key behaviour); immediate retry without backoff (one retry).
- Item 9 in the closing comment instead of the migration — an applied migration cannot be edited (sqlx checksum).

### Pass 2 — 2026-12-23 (same three layers)

No High; the Mediums of the blind layer are pass-1 decisions (lock test not discriminating, autocommit share lock, item 7 untested) or not reachable (a trashed credit is reactivated before the insert, so "already present" is never false). DE / IT: no finding.

Fixed (Low):
- The rename test asserts the find-or-create waits on the row being renamed (as the trash test).
- After the upsert, a row trashed before the share-locked read (autocommit paths) no longer gives an internal error: the upsert runs once more and creates the name.
- The record says the one visible effect (a wrong refusal lifted).

Accepted: a legacy duplicate (slot ≠ 0) is not tried when the lowest-id namesake is trashed or renamed meanwhile — goes with the duplicate merge (#591); the duplicate code stays a string (existing pattern); long lines left as written (no formatter on this repository).

The story is clean (Rule #6).
