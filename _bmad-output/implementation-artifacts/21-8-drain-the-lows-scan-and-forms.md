# Story 21.8: Drain the Lows — scan and forms (closes #661, #665, #667, #669, #672, #679)

Status: review

## Story

As a librarian,
I want the small faults found in the epic 17 reviews fixed,
so that scanning and typing codes behave the same in every case.

## Context

Epic 21 (`_bmad-output/planning-artifacts/epics.md`, Story 21.8), decisions D12, D13, D16 approved by the project lead on 2026-12-05 (Rule #24 "drain the Lows"). Read each issue in full (`gh issue view 661 665 667 669 672 679`): the item numbers below refer to their lists. Read CLAUDE.md "V-code reading (story 17-1)", "One ISBN rule (story 17-3)", "Typed UPC check (story 17-4)", "Title id search (story 17-5)", "Irregular scanned code (story 16-5)".

**This branch starts from `story/21-4-rust-markup-text-translated`** (PR open, not merged yet): 21-4 added the `rust_markup_text_is_localized` check to `src/templates_audit.rs`; this story adds the `field_refusal` slot-id check after it. It is rebased on `main` once 21-4 merges.

## Decisions (approved, 2026-12-05)

- **D12 (#661 item 1):** a lowercase L-code (`l0042`) is read as `L0042` everywhere a V-code is already read case-blind (positive shape: `[lL]` + exactly 4 digits), never rewritten otherwise; the duplicate-scan guard compares codes case-blind.
- **D13 (#667):** `GET /api/v1/titles?q=%23<id>` answers an empty page for `page > 1`; the web type-ahead is unchanged.
- **D16 — accepted without code, said in each closing comment** (do not change them): #665 (all four items), #667 (type-ahead per prefix, `#42` always an id, reading order, coverage), #669 items 1–6 (item 7 was fixed by story 19-4), #672 items 1, 4–8, #679 items 4, 8, 9.
- No new copy is planned: every message involved exists. If an item needs a new or reworded message, implement your best proposal (EN/FR/DE/IT) and list it as an open question (Rule #25).

## Acceptance Criteria

1. Fixed:
   - #661 items 1, 2, 3, 5 — lowercase L-codes read as L-codes (D12); the duplicate-scan guard (`static/js/scan-field.js`, `DUPLICATE_SCAN_WINDOW_MS`) compares codes case-blind; a `POST /loans` route test with `v0042`; the catalog scan's code messages in the request locale.
   - #667 — the API answer for `page > 1` on a `#<id>` query (D13).
   - #669 items 8 (a prefixed ISBN with a wrong check digit reaches the checksum message), 9 (that message in the request locale), 10 (the expected-tome form names a check-digit error), 11 (refusals logged below `error`), 12 (a separator-only ISBN refused on the wish list).
   - #672 items 2 and 3 — `create_from_code` takes the request locale; the post-save display shows ISSN and UPC.
   - #679 items 1, 2, 3, 5, 10 — `aria-invalid` on a refused field (and cleared when the refusal goes); the refusal slot emptied when a request starts, the "keep as entered" box kept; the UPC slot emptied on a media-type change; the templates audit checks every `field_refusal` slot id exists in a template; `hx-sync="this:replace"` on the wish-list preview.
2. Each fix has its unit test; the visible ones have an E2E case (lowercase L-code on `/catalog`, the prefixed ISBN with a wrong check digit, `aria-invalid` set and cleared) in a new spec of this story (own spec id, `VCODE_BLOCKS` entry if it needs V-codes, own L-codes — check the `freeLcodePair` ranges in use: bucket 9 400–498 (21-4), 600–798 (21-3), 800–998 (epic20-smoke)).
3. In the story's Dev Agent Record, a table: issue → item → fixed (where, test) or accepted (D16); it becomes the closing comments.
4. `src/templates_audit.rs` is ~1 850 lines: split it (e.g. move the Rust-markup checks into a submodule) before adding the slot-id check, so it stays under 2 000 (Rule #12); no check's behaviour changes in the split.

## Dev Notes

- Rule #20: L-code reading is a positive shape (`[lL]` + 4 ASCII digits); everything else untouched. Rule #21: emptying a slot never moves focus.
- No `cargo fmt`. Station rules (shared machine, mandatory): every heavy command — first build of this worktree, full `cargo test`, `cargo clippy --all-targets`, `./scripts/e2e-reset.sh`, Playwright — as `flock -w 10800 /tmp/station-heavy.lock mem-guard <command>`, one at a time, after `free -g` shows ≥ 8 GB available. `CARGO_TARGET_DIR=/home/gcorbaz/devel/.wt-targets/21-8`. Rust DB tests on 3317 (shared, reuse, never stop or recreate), `DATABASE_URL=mysql://root:root_test@127.0.0.1:3317/mybibli_rust_test`, `SQLX_OFFLINE=true`. E2E stack on 18080, shared: reset and run inside one `flock`, then `docker compose -f tests/e2e/docker-compose.test.yml down -v`. Never touch containers named `kesh-*`, ports 3306/3307 or `kesh_*` databases. Playwright browsers only with `PLAYWRIGHT_SKIP_BROWSER_GC=1`. Use a private log directory, not the shared scratchpad.

## Dev Agent Record

### Agent Model Used

Claude Opus 5.5 (claude-opus-5-5)

### Issue → item → outcome

| Issue | Item | Outcome |
|---|---|---|
| #661 | 1 lowercase L-codes | Fixed (D12): `LocationService::normalize_lcode` (`[lL]` + 4 ASCII digits → `L…`, else `None`), used by `catalog_code::detect_code_type` (catalog + home scans, `normalized_code`) and `search::detect_code`. Tests: `services::locations` `normalize_lcode_*`, `catalog_code` `a_lowercase_lcode_is_read_as_its_canonical_lcode`, `scan_and_forms_lows::a_lowercase_lcode_activates_that_location`, `…home_scan_opens_a_location_from_a_lowercase_lcode`, E2E `scan-and-forms-lows` test 1. |
| #661 | 2 mixed-case double read | Fixed: `scan-field.js::isDuplicateScan` compares upper-cased codes. Test: E2E `scan-and-forms-lows` test 1 (`mybibliIsDuplicateScan`). |
| #661 | 3 loan form route test | Fixed: `scan_and_forms_lows::the_loan_form_takes_a_lowercase_vcode` (`POST /loans` with `v0042`). |
| #661 | 4 E2E V-code ranges | Already fixed by story 19-2 (`specVcode` blocks); not in this story's list. |
| #661 | 5 scan messages in the request locale | Fixed: every `t!` of `routes/catalog.rs` (scan, scan-with-type, skeleton, context banner, session counter, delete) takes the request locale; `context_banner_html` / `session_counter_html` / `activate_scanned_title` take `loc` (callers in `catalog_title_form.rs`, `catalog_contributors.rs`). Test: `scan_and_forms_lows::the_catalog_scan_answers_in_the_request_locale`. |
| #665 | 1–4 | Accepted (D16), no code. |
| #667 | API `q=#<id>` page > 1 | Fixed (D13): `api_v1::list_titles` answers an empty page past page 1 (totals kept: 1 item, 1 page). Test: `scan_and_forms_lows::the_api_answers_an_empty_page_past_an_id_hit`. |
| #667 | type-ahead per prefix, `#42` always an id, reading order, coverage, full-page filter note | Accepted (D16), no code. |
| #669 | 1–6 | Accepted (D16). |
| #669 | 7 | Fixed by story 19-4 (D16). |
| #669 | 8 prefixed ISBN, wrong check digit | Fixed: `detect_code_type` classifies an input with an `ISBN` prefix whose `parse_isbn` fails on the checksum as `isbn` (kept as typed, Rule #20; without the prefix the 17-3 classification is unchanged — `2-07-036024-0` stays unknown, a bare 10-digit code stays a product code); the scan's ISBN arm shows a `BadRequest` refusal instead of the generic creation failure. Tests: `catalog_code` `a_written_isbn_with_a_wrong_check_digit_is_an_isbn`, `scan_and_forms_lows::a_prefixed_isbn_with_a_wrong_check_digit_gets_the_checksum_refusal`, E2E test 2. |
| #669 | 9 checksum message locale | Fixed: `TitleService::create_from_isbn` / `create_from_code` take `loc`. Tests: `upc_checksum_guard::refusals_are_worded_in_the_callers_locale`, `scan_and_forms_lows::the_catalog_scan_answers_in_the_request_locale`. |
| #669 | 10 expected-tome check-digit hint | Fixed: `ExpectedTomeError::InvalidIsbn { checksum }`; `localized` uses `error.isbn.invalid_checksum` when the check digit fails (MCP `Display` unchanged). Test: `expected_tomes::normalize_isbn_tells_a_check_digit_from_a_shape` (+ both variants in `all_errors`). |
| #669 | 11 refusals logged below `error` | Fixed: `catalog_title_form::creation_error_message` logs refusals at `info` (duplicate ISBN too), failures at `error`. Tests: `routes::catalog_title_form::tests` (traced). |
| #669 | 12 separator-only ISBN on the wish list | Fixed: `wishlist::carried_isbn` (blank → none, anything else through `parse_isbn`). Tests: `carried_isbn_refuses_separators_alone`, `scan_and_forms_lows::the_wish_list_refuses_a_separator_only_isbn`. |
| #672 | 1, 4–8 | Accepted (D16). |
| #672 | 2 `create_from_code` locale | Fixed (see #669 item 9). |
| #672 | 3 post-save ISSN / UPC | Fixed: `titles::metadata_display_html` renders ISBN, ISSN, UPC lines. Test: `metadata_display_html_shows_isbn_issn_and_upc`. |
| #679 | 1 `aria-invalid` | Fixed: `title-form.js` MutationObserver sets / removes `aria-invalid` on every field naming a `[data-field-slot]` as it fills / empties. Test: E2E tests 3 and 4. |
| #679 | 2 slot emptied at request start | Fixed: `htmx:beforeSend` of a form empties its slots, except a slot holding a control (the "keep as entered" box). Covered by E2E test 3 (same refusal twice). |
| #679 | 3 UPC slot on media-type change | Fixed: a `change` of a form's `media_type` empties the slots of its `upc` field. Test: E2E test 4. |
| #679 | 4, 8, 9 | Accepted (D16). |
| #679 | 5 slot ids audited | Fixed: `templates_audit` split (Rust-markup checks moved to `src/templates_audit/rust_markup.rs`, checks unchanged; both files skipped by the `src/` scans via `is_audit_source`), then `field_refusal_slot_ids_exist_in_a_template` (literals, same-file consts, forwarded parameters followed to their callers) + `refusal_slot_ids_follow_literals_consts_and_forwarded_parameters`. |
| #679 | 6, 7 | Already fixed by story 19-4. |
| #679 | 10 `hx-sync` | Fixed: `hx-sync="this:replace"` on `#wishlist-isbn-form`. |

### Gates

All under `flock` + `mem-guard`, `CARGO_TARGET_DIR=~/devel/.wt-targets/21-8`, test DB on 3317.

- `cargo clippy --all-targets -- -D warnings`: clean (after one `sliced_string_as_bytes` fix; the only later change is a test string literal in `rust_markup.rs`).
- `cargo test --lib` (full): 2 086 passed + 1 failed on the first run (`i18n::audit` read the planted `t!("k")` of the new audit test as a missing key — planted key changed to `error.bad_request`), then `i18n::audit` + `templates_audit`: 42 passed. Targeted modules (catalog, catalog_code, catalog_title_form, titles, wishlist, api_v1, search, locations, expected_tomes, title, isbn, templates_audit): 245 passed.
- `cargo test --test integration` (full, includes `locale_parity::`, `test_hygiene::`, `every_test_file_is_declared`, new `scan_and_forms_lows::` 7 tests): 1 106 passed, 0 failed.
- `cargo sqlx prepare --check`: not needed (no `query!` changed).
- `cd tests/e2e && npx tsc --noEmit`: clean. `waitForTimeout` grep gate: clean. `tests/e2e/vcode-literals.sh`: clean (two allow-listed literals).
- E2E, `./scripts/e2e-reset.sh` (stamp 8f3c1fa2 checked) then the whole `chromium` project (`CI=true --workers=2 --no-deps --project=chromium`, which holds the new spec and every spec on the scan field, loans, wish list, expected tomes, title forms, API): 512 passed, 2 skipped (pre-existing `test.skip`), 0 failed, 0 flaky, 3.3 min. Instance projects (settings, session timeout, cover check, purge, restore, epic19 smoke) not run: untouched by this story.

### Review pass 1 (2026-12-05) — 1 Medium, 6 Lows, all fixed

- **M1 — `hx-sync="this:replace"` did not stop a stale preview.** `static/js/wishlist-new.js`: typing in `#isbn-input` sends `htmx:abort` to the form before clearing the preview, and a `htmx:beforeSwap` listener drops any `#wishlist-isbn-form` answer whose submitted ISBN differs from the field's current value. E2E "a lookup still in flight when the ISBN changes never shows its card" (route held, ISBN changed, route released, no card).
- **L1 — `VolumeService::assign_location` takes `loc`**; its refusals (`error.not_found`, `feedback.lcode_not_found`, `feedback.location_organizational`) are in the request locale and logged at `info` in `catalog.rs` (other errors stay `error`). Integration `the_lcode_shelve_refusal_is_in_the_request_locale`.
- **L2 — the ISBN / ISSN / UPC lines of `titles.rs` stay under the 21-4 audit:** one literal `format!` with its markup per code type, the three entries kept in `ALLOWED_FORMAT_TEXT_SITES`.
- **L3 — `title-form.js`'s observer also resyncs slots found in `addedNodes`** (and their descendants).
- **L4 — template id pattern `(?:^|\s)id="…"`** (no `data-…-id=` / `hx-…id=` false match); unit `template_id_pattern_reads_id_attributes_only`.
- **L5 — the E2E proves the slot is empty while the request is in flight** (preview route held, slot asserted empty, then released).
- **L6 — the UPC #384 refusal is logged at `info`** (`log_upc_creation_error`, both UPC arms); unit `a_upc_refusal_is_logged_below_error`.

Gates after the fixes and the rebase onto `origin/main` (`cc3b19ff`, 21-4 + 21-6 + 21-7): `cargo clippy --all-targets -- -D warnings` clean; `cargo test --lib` (templates_audit, i18n::audit, catalog, titles, wishlist, volume, expected_tomes, locations, api_v1): 235 passed; `cargo test --test integration` (scan_and_forms_lows, locale_parity, scan_vcode_case, scan_existing_label, scan_undo_integration, shelving, scan_title_context, wishlist, volume, upc_checksum_guard, search_isbn10): 165 passed; `tsc --noEmit`, `waitForTimeout` grep, `english-literals.sh`, `modal-confirm-clicks.sh`, `vcode-literals.sh`, `gates-selftest.sh`: clean; E2E after `e2e-reset.sh` (stamp `17de320c` checked), `CI=true --workers=2 --no-deps`, this story's spec + wish-list, series-gap, catalog title / volume / ISBN / media-type, scan duplicates, scanner-guard, shelving, phantom-volume specs: 77 passed, 0 failed, 0 flaky. One intermediate failure fixed: the first L2 version (`format!("ISBN: {}")` without markup) left the three allowlist entries stale.

### Open questions (Rule #25 — visible behaviour to approve)

1. **Expected-tome form, wrong check digit:** shows the existing `error.isbn.invalid_checksum` ("Invalid ISBN: the check digit does not match — check for a typo", FR/DE/IT existing) instead of `expected_tome.error.invalid_isbn`. No new key.
2. **Scan of an ISBN with a wrong check digit reaching the server** (`ISBN 978-2-07-036024-7`, `978-2-07-036024-7`): the checksum refusal now shows in the scan's error entry, with its "Retry" / "Edit manually" buttons (same entry as the #384 UPC refusal). Before: "code not recognized" (prefixed) or the generic creation failure (hyphenated ISBN-13). A hyphenated ISBN-10 with a wrong check digit without prefix (`2-07-036024-0`) still answers "code not recognized" (17-3 classification kept, tests `…keeps_raw_classification`).
3. **API `q=#<id>&page=2`:** empty `items`, `page: 2`, `total_pages: 1`, `total_items: 1` (totals describe the hit, as for any query asked past its last page). A miss is unchanged (`total_pages: 0`).
4. **`aria-invalid` on the UPC warning:** the field is marked invalid while the "keep as entered" warning is shown too (the code is not saved as is until confirmed).
5. **Request-start emptying:** a refusal hint disappears for the time of the request, then the answer fills it again.
6. **L-code shelve refusals in the request locale** (review L1): "location not found" / "location is organizational" on `/catalog` now follow the user's language (they were in the instance default before).
7. **Wish-list preview:** typing in the ISBN field cancels a lookup in progress; a card for a previous ISBN never appears.

No new or reworded locale string.

### Completion Notes List

- `templates_audit.rs` 1 853 → ~1 430 lines; `templates_audit/rust_markup.rs` ~640 lines.
- Slot-id check limitation: a wrapper parameter whose type holds a comma inside `<…>` would shift the parameter index (none today).
- `vcode-literals.sh`: the spec's two literals (pure-function arguments, nothing created) allow-listed.

### File List

- `src/services/locations.rs` — `normalize_lcode` + tests
- `src/routes/catalog_code.rs` — lowercase L-code, prefixed ISBN with a wrong check digit + tests
- `src/services/search.rs` — L-code arm through `normalize_lcode`
- `src/routes/catalog.rs` — request locale throughout, ISBN refusal shown
- `src/routes/catalog_contributors.rs`, `src/routes/catalog_title_form.rs` — `context_banner_html(…, loc)`; refusal logging + tests
- `src/services/title.rs` — `create_from_isbn` / `create_from_code` take `loc`
- `src/routes/api_v1.rs` — empty page past a `#<id>` hit
- `src/services/expected_tomes.rs`, `src/routes/series_expected_tomes.rs` — `InvalidIsbn { checksum }` + tests
- `src/routes/wishlist.rs` — `carried_isbn` + test
- `src/routes/titles.rs` — ISSN / UPC in the post-save display + test
- `src/templates_audit.rs`, `src/templates_audit/rust_markup.rs` (new) — split, `is_audit_source`, slot-id check
- `static/js/scan-field.js`, `static/js/title-form.js` — case-blind guard; `aria-invalid`, slot emptying
- `templates/pages/wishlist_new.html` — `hx-sync="this:replace"`
- `tests/scan_and_forms_lows.rs` (new), `tests/integration.rs`, `tests/upc_checksum_guard.rs`, `tests/search_isbn10.rs`
- `tests/e2e/specs/journeys/scan-and-forms-lows.spec.ts` (new), `tests/e2e/vcode-literals.sh`

### Review pass 2

No Medium+. Two Lows fixed: the M1 E2E now waits for the submit button to be enabled (request ended, any swap done) before asserting no stale card; the 17-4 doc comment moved back onto `upc_creation_error_message`.
