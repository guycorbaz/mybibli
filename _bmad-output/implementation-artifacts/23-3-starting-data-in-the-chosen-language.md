# Story 23.3: Starting data in the chosen language (closes #819)

Status: done

## Story

As someone installing mybibli,
I want genres, conditions, roles and location types in my language,
So that I do not rename them one by one.

Epic 23, decision D10; names approved 2026-12-26 (table in `epics.md`).

## Acceptance Criteria

1. The wizard's first completion renames each seeded row still carrying its original name (`services::starting_data`), in the default language chosen at step 3.
2. A row renamed, deleted, or whose new name is taken (Trash included) is left alone; the wizard completes in every case, a database error included (logged).
3. "Used by nothing" is checked for the whole database: one title or one location, Trash included, and no row is renamed. Volumes and credits belong to titles, so no other use exists. An older library that finishes the wizard late therefore keeps its names (D10).
4. A finished wizard never renames, and nothing is renamed by itself: with `MYBIBLI_SKIP_SETUP` only an administrator who opens `/setup` and finishes it does it.
5. The default genre (`default_genre_id`) and the author role (`is_primary`) are found by id and mark: a scan in German files into "Nicht zugeordnet".

## Interleavings (Rule #22)

No new lock. Each rename is the administration's own versioned `rename`.

| Meanwhile | Outcome |
|---|---|
| An administrator renames or deletes the row | Version refused, the row is left alone, the others are named |
| A scan creates the first title | The genre is held by id: the title shows the new name |
| Two completions | Versions refuse a second rename; both answers succeed, the last date written is kept |
| A crash before the completion date is written | The next completion finishes the rest |

## Senior Developer Review (AI)

### Pass 1 — 2026-12-26

- [High] Six lists put the author first by the name "Auteur" → `cr.is_primary`, and an audit refuses a role found by its name.
- [Medium] A row changed meanwhile stopped the naming of all the others (`VersionMismatch`) → each row on its own, logged. Two completions could answer 409 → the date's version is read after the naming, a lost race succeeds.
- [Low] Tests: French and Italian, a location in use, a failing rename, two completions, the author first in German. AC4 reworded.
- For 23.13: the manual's configuration chapter says the starting genres are in French.

### Pass 2 — 2026-12-26

No High, no Medium. Two Lows, wording only (the date kept by two completions; comments naming the role "Auteur"), fixed.

### Local gates — 2026-12-27

Clippy 0. Rust: 2162 unit and 1177 integration tests passed. Browser suite: 562 passed, 2 skipped. Setup wizard: passed.
