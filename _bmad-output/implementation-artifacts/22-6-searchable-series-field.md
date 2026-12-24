# Story 22.6: A searchable series field on the title page (#789 part 1)

Status: done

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
5. **Title page.** The series `<select>` becomes a text input `#assign-series` (label `nav.series` stays "Series", placeholder `series.search_placeholder`) plus the hidden `series_id` and a polite status line announcing `series.search_count_one` / `series.search_count_other` / `series.search_none`. The title page handler no longer calls `SeriesModel::list_all_names` (removed: no other reader; its test file becomes the `search_by_name` tests). The form shows for Librarian+ when the library has at least one live series (D8 drops that condition in 22-7). Omnibus toggle and position prefill work as before.
6. **No series chosen.** Submitting without a chosen series shows `series.search_choose` under the field (`#assign-series-error`, `aria-describedby`, `aria-invalid`), focus stays in the field, nothing is posted; the server also refuses a missing or empty `series_id` with the same message (a client without JS).
7. **Tests.** Unit: `like_prefix_pattern`. DB (`tests/series_search_by_name.rs`): contains, prefix first, trashed excluded, limit, `%` / `_` escaped, "asterix" finds "Astérix". Route: Anonymous refused, empty / 1-character / 256-character query `[]`, a match returned as `{id, name}`; the assign route refuses an empty `series_id`. E2E (`series-combobox.spec.ts`): types part of a series name, chooses it with the keyboard, assigns, reads the series on the title; submits with no choice and reads the hint next to the field (Rule #3). Specs that used `selectOption` on `#assign-series` go through a new `helpers/series.ts::chooseSeries`.

## Decisions (Rule #25)

D7 and its copy were approved with the epic. Nothing visible was added beyond them so far.

## Dev Agent Record

- `src/utils.rs`: `like_escape` (private) shared by `like_contains_pattern` and the new `like_prefix_pattern`; unit test.
- `src/models/series.rs`: `search_by_name` (`ORDER BY (name LIKE prefix) DESC, name, id`, limit), `any_live`; `list_all_names` removed (its only reader was the title page).
- `migrations/20261224100000_series_name_collation.sql`: `series.name` → `utf8mb4_unicode_ci`.
- `src/routes/series.rs`: `series_search` (`SERIES_SEARCH_LIMIT` = 15, query length counted in characters, 2..=255), route `/series/search` in `routes/mod.rs`.
- `src/routes/title_series_assign.rs`: `series_id` read as an optional string; `chosen_series_id` (digits, > 0) or `BadRequest(series.search_choose)`; unit test.
- `src/routes/titles.rs` + `templates/pages/title_detail.html`: `has_series` replaces `all_series`; the `<select>` is a text input `#assign-series` with hidden `#assign-series-id`, listbox `#assign-series-listbox`, status `#assign-series-status`, hint `#assign-series-error`; the combobox copy as data attributes.
- `static/js/autocomplete.js` (new, replaces `contributor.js`): declarative wiring, `aria-activedescendant`, stale answers dropped (request sequence), typing clears the hidden id, the optional required-choice guard on submit; `autocomplete:chosen` / `autocomplete:cleared` events for 22-7. The contributor form uses it (`templates/components/contributor_form.html`).
- Locales: `series.search_placeholder`, `search_choose`, `search_none`, `search_count_one`, `search_count_other` (approved copy) in the 4 files; `series.select_series` removed (no reader).
- Tests: `tests/series_search_by_name.rs` (8: contains / prefix first, trashed, limit, metacharacters, accents, route answer and short / long / blank queries, Anonymous, assign refusal); `tests/e2e/helpers/series.ts::chooseSeries` replaces `selectOption` in 6 specs; `series-combobox.spec.ts` (keyboard choice + assign, the no-choice hint, the contributor combobox by keyboard).
- Gates: clippy `--all-targets` clean; `series_search_by_name`, `locale_parity`, `test_hygiene`, `series_empty_state` 19 passed; lib `templates_audit`, `routes::titles`, `title_series_assign`, `utils` 61 passed; tsc and the four grep gates clean; the 9 touched / series / contributor specs 30 passed on a reset stack.

## Senior Developer Review (AI)

### Pass 1 — 2026-12-24 (Blind Hunter, Edge Case Hunter, Acceptance Auditor)

Fixed:
- [High] The E2E spec id "SB" was already used by `proposal-side-by-side.spec.ts` (same ISBNs scanned) → `series-combobox.spec.ts` uses "SJ".
- [Medium] A pending keystroke timer or a late answer reopened the list after a choice, Escape, a blur or a refused submit → `cancel()` (timer cleared, request sequence bumped) on each of them.
- [Medium] The refusal hint was not announced → `role="alert"`, its text rewritten on every refused submit.
- [Medium] "No series matches …" reached screen readers only → the status line is visible (small grey text under the field).
- [Low] Hidden id restored by a reload while the text is empty → `autocomplete="off"` on the hidden field and cleared at setup when the text is empty.
- [Low] A field whose listbox arrives in a later mutation was marked wired and stayed inert → wired only once its listbox exists.
- [Low] One document click listener leaked per HTMX re-swap of the contributor form → the listener removes itself once the field is out of the page.
- [Low] Tab out of the field left the list open → closed on blur (options keep the focus with `mousedown`).
- [Low] The field was not exposed as required → `aria-required="true"`.
- [Low] The 2-character minimum was counted in UTF-16 units on the client → `Array.from(query).length`, as the server counts characters.
- [Low] A failed lookup left the previous count in the status line → cleared.
- [Low] The contributor listbox had no accessible name → `aria-labelledby` its label.
- [Low] `any_live` untested → `any_live_reads_only_live_series`.
- [Low] AC5 named `series.name` for the label → `nav.series` (the code was right).

Accepted without code:
- [Medium] An expired session makes the lookups fail silently (the login page is fetched as JSON). The borrower search (`loan-borrower-search.js`) already behaves the same way; the session-timeout toast warns before expiry. The visible behaviour needs the lead's decision → issue #796 (P3).
- [Medium] Assigning a series now needs JavaScript (the `<select>` worked without). mybibli's forms are HTMX-driven throughout; the server still refuses an absent choice with the same message.
- [Low] "15 series found" when more match: the limit is D7's; typing more narrows the list.
- [Low] LIKE compares character by character, so "coeur" does not find "cœur"; the pinned collation also makes the duplicate-name check treat "ß" = "ss" (as the proposal checks already do).
- [Low] Escape in the field is always kept from the page's other handlers (contributor.js behaviour, kept).
- [Low] The hint stays until a series is chosen (a refusal stays until it is fixed).
- [Low] A direct visit to `/series/search` by an anonymous visitor returns there after login (a JSON page; no link leads there).

### Pass 2 — 2026-12-24

Fixed:
- [Medium] Pinning `series.name` made it the only Trash name column with a fixed collation: on an install whose default collation differs (an external or older MariaDB, MariaDB 11's `uca1400`), the Trash `UNION ALL` (list, count, name search) failed with "Illegal mix of collations" → each arm reads its name as `CONVERT(… USING utf8mb4) COLLATE utf8mb4_unicode_ci` (`TrashModel::union_item_name`); regression test `the_trash_union_survives_a_different_default_collation` (fails without the fix, "Illegal mix of collations for operation 'UNION'").
- [Low] Pressing the listbox scrollbar blurred the field and closed the list → `mousedown` is prevented on the whole listbox.
- [Low] Escape, blur and an outside click left "N series found" under a closed field → the status is cleared.
- [Low] The outside click closed without cancelling a pending lookup → `cancel()`.
- [Low] Data names in the spec still said "SB" → "SJ".

German and Italian lines: checked against the approved table, identical.

### Pass 3 — 2026-12-24

No Medium or High finding. Fixed: [Low] a doc comment left on `union_item_name` belonged to `get_item_name_column`. German and Italian lines identical to the approved table. The story is clean (Rule #6).
