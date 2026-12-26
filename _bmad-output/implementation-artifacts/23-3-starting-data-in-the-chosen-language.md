# Story 23.3: Starting data in the chosen language (closes #819)

Status: in-progress

## Story

As someone installing mybibli,
I want genres, conditions, roles and location types in my language,
So that I do not rename them one by one.

Epic 23, decision D10; names approved 2026-12-26 (table in `epics.md`).

## Acceptance Criteria

1. The wizard's first completion renames each seeded row still carrying its original name (`services::starting_data`), in the default language chosen at step 3.
2. A row renamed, deleted, or whose new name is taken (Trash included) is left alone; the wizard completes in every case, a database error included (logged).
3. "Used by nothing" is checked for the whole database: one title or one location, Trash included, and no row is renamed. Volumes and credits belong to titles, so no other use exists. An older library that finishes the wizard late therefore keeps its names (D10).
4. A finished wizard, or `MYBIBLI_SKIP_SETUP`, never renames.
5. The default genre (`default_genre_id`) and the author role (`is_primary`) are found by id and mark: a scan in German files into "Nicht zugeordnet".

## Interleavings (Rule #22)

No new lock. Each rename is the administration's own versioned `rename`.

| Meanwhile | Outcome |
|---|---|
| An administrator renames or deletes the row | Version refused, the row is left alone |
| A scan creates the first title | The genre is held by id: the title shows the new name |
| Two completions | Versions refuse the second; names already changed are not seeded names |
| A crash before the completion date is written | The next completion finishes the rest |
