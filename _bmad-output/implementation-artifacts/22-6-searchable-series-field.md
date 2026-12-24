# Story 22.6: A searchable series field on the title page (#789 part 1)

Status: ready-for-dev

## Story

As a librarian,
I want to find a series by typing part of its name,
So that adding a title to a series stays quick in a large library.

Epic 22, decision D7 (approved with the epic, 2026-12-23); copy approved with the epic (table "22.6 / 22.7 Series field"). Part 2 (create a series from the field, D8) is story 22-7, which builds on this story's module. Couplings named by the epic: `static/js/contributor.js` (moved into `autocomplete.js`, contributor specs re-run here), the title page series form (`templates/pages/title_detail.html`, `src/routes/titles.rs`), one migration (after 22-2's), the `series` locale block.

## Acceptance Criteria

1. **Search endpoint.** `GET /series/search?q=` — Librarian+ (Anonymous: the usual login redirect / refusal), JSON `[{id, name}]`. The query is trimmed; fewer than 2 or more than 255 characters → `[]`. At most 15 live series, names starting with the query first, then names containing it, each group by name then id; case and accents ignored ("asterix" finds "Astérix"); `%`, `_` and `\` match themselves.
2. **Model.** `SeriesModel::search_by_name(pool, query, limit)` uses `like_contains_pattern` and a new `like_prefix_pattern` (`src/utils.rs`, same escaping, `query%`). Trashed series are never returned.
3. **Collation.** A migration pins `series.name` to `utf8mb4_unicode_ci` (`VARCHAR(255) NOT NULL`, as `labels.name`); no constraint changes (no unique index on it).
4. **Shared combobox.** `static/js/autocomplete.js` holds the combobox, wired declaratively (`data-autocomplete-url`, `-listbox`, `-hidden`, optional `-status` and its labels): `role="combobox"`, `aria-expanded`, `aria-controls`, `aria-autocomplete="list"`, `aria-activedescendant` on the highlighted option; listbox with `role="option"` children; from 2 characters, 300 ms after the last keystroke; ArrowDown / ArrowUp move, Enter chooses the highlighted option (and does not submit the form), Escape closes, a click outside closes; typing clears the hidden id; a late answer for an older query is ignored. `contributor.js` is removed and the contributor form uses the module; the contributor E2E specs stay green.
5. **Title page.** The series `<select>` becomes a text input `#assign-series` (label `series.name` stays "Series", placeholder `series.search_placeholder`) plus the hidden `series_id` and a polite status line announcing `series.search_count_one` / `series.search_count_other` / `series.search_none`. The title page handler no longer calls `SeriesModel::list_all_names` (removed: no other reader; its test file becomes the `search_by_name` tests). The form shows for Librarian+ when the library has at least one live series (D8 drops that condition in 22-7). Omnibus toggle and position prefill work as before.
6. **No series chosen.** Submitting without a chosen series shows `series.search_choose` under the field (`#assign-series-error`, `aria-describedby`, `aria-invalid`), focus stays in the field, nothing is posted; the server also refuses a missing or empty `series_id` with the same message (a client without JS).
7. **Tests.** Unit: `like_prefix_pattern`. DB (`tests/series_search_by_name.rs`): contains, prefix first, trashed excluded, limit, `%` / `_` escaped, "asterix" finds "Astérix". Route: Anonymous refused, empty / 1-character / 256-character query `[]`, a match returned as `{id, name}`; the assign route refuses an empty `series_id`. E2E (`series-combobox.spec.ts`): types part of a series name, chooses it with the keyboard, assigns, reads the series on the title; submits with no choice and reads the hint next to the field (Rule #3). Specs that used `selectOption` on `#assign-series` go through a new `helpers/series.ts::chooseSeries`.

## Decisions (Rule #25)

D7 and its copy were approved with the epic. Nothing visible was added beyond them so far.

## Dev Agent Record

(filled during development)
