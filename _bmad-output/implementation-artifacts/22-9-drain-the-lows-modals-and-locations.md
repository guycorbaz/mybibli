# Story 22.9: Drain the Lows — modals and locations (closes #710, #781)

Status: done

## Story

As a librarian,
I want modal errors that always make sense and location refusals that say what to do,
So that I am never left with raw proxy text or a dead end.

Epic 22, decisions D12 (#710) and D13 (#781), approved with the epic (2026-12-23); copy approved with the epic (table "22.9 Locations (#781)": `location.cycle_detected_parent`, `location.organizational_blocked_has_volumes_one` / `_other`, `feedback.lcode_not_found`). Rule #24 "drain the Lows". Planned after 22-7 (both touch the modal; the 22-7 specs are re-run).

## Acceptance Criteria

1. **#710 item 1 — foreign error body.** A failed answer to a Pattern A modal's Confirm is shown inside the modal (`[data-modal-error]`) only when its body is exactly one `.feedback-entry` element (positive shape, as `mybibli.js`'s `serverFeedbackEntry`); any other body — a reverse proxy's HTML 502 page, plain text, an empty body — shows the localized generic line (`error.server_error_retry`) there instead. Every Pattern A modal's own error bodies are checked to be entries before the change.
2. **#710 item 2 — network error, timeout, abort.** A Confirm request that ends with `detail.error` (htmx's `onerror` / `ontimeout` / `onabort`) is a failure: the modal stays open with the generic line; nothing is closed as if it had succeeded.
3. **#710 item 3 — request locale.** The `t!()` calls the issue lists take the request locale: `src/services/locations.rs` (create and update refusals: `lcode_exhausted`, `validation.required`, `lcode_invalid`, `lcode_duplicate`, `lcode_in_trash`, `error.not_found`, `invalid_node_type`), `src/routes/catalog_contributors.rs` (`contributor.added` / `removed`, `error.internal`, the contributor form labels). `catalog.rs::session_counter_html` already takes it (fixed since the issue was filed).
4. **#710 item 4 — generic line in JS.** The dismiss button of the generic line built by `mybibli.js` takes its accessible name from the locale bundle (`feedback.dismiss_aria`), and the English fallback text of the generic line is removed from `mybibli.js` and `modal.js`.
5. **#710 accepted, not coded (D12).** Item 5 (duplicate entries when a modal is closed mid-request) and the two "also kept" notes (`feedback.dismiss_aria` duplicating `session.dismiss_aria`; a parent keeping its fold toggle over an empty group until reload) are accepted and named item by item in the closing comment, posted before the PR merges (Rule #24).
6. **#781 — location messages (D13).** The edit form's cycle refusal reads `location.cycle_detected_parent`; `location.cycle_detected` is kept for the move action. The organisational refusal reads `location.organizational_blocked_has_volumes_one` for one volume and `…_other` (with the count) otherwise. `feedback.lcode_not_found` reads the new copy. Texts verbatim from the approved table, four locales.
7. **Tests.** Unit tests pin the locale of each `t!()` moved. E2E: a modal Confirm answered with a non-entry 502 body (route interception) reads the generic line in the modal, not the body; a location made organisational while it holds one volume, then two, reads each message next to the field (Rule #3). `series-create-from-title.spec.ts` and `series-combobox.spec.ts` are re-run.

## Decisions (Rule #25)

D12, D13 and the copy were approved with the epic. Edge cases settled during development, **pending the lead's approval** before the merge:

- **D-22-9-1 — the generic line on a network error (approved by the lead on 2026-12-24).** htmx gives status `0` for a network error, a timeout or an abort. With no new copy allowed (D12), the modal then reads the existing generic line with that status — "Server error (0) — please try again." A network drop also raises the connection-lost overlay, as before — now behind the open modal (a native dialog is above everything): its Retry button cannot be reached until the modal is closed, the overlay leaves by itself once `/health` answers again, and Confirm can be pressed again from the modal (review pass 1).
- **D-22-9-2 — no English text left in JS (approved by the lead on 2026-12-24).** The generic line and its dismiss name come from the `#i18n-bundle` island every `layouts/base.html` page carries. If the island were missing or unreadable (no page ships that way), the line shows the status number alone and the dismiss button keeps its visible "×" as its name — language-neutral, instead of the English "Server error (N)" / "Dismiss".
- **D-22-9-3 — `location.cycle_detected` has no reader today (approved by the lead on 2026-12-24).** D13 keeps this key "for the move action"; mybibli has no separate move action today (a location's parent changes on the edit form only), so after this story no code reads the key. It is kept, unchanged, in the four locale files as D13 says.
- **D-22-9-4 — two own error bodies now read the generic line (approved by the lead on 2026-12-24).** The audit of every Pattern A Confirm (AC1, see Dev Agent Record) found all own error bodies to be one entry, with two exceptions that D12's rule ("exactly one `.feedback-entry`") turns into the generic line: (a) on `/catalog` only (CR #300 "add another copy" Confirm, contributor delete Confirm), an error answered while the session has metadata results waiting carries the error entry **plus** those results as out-of-band entries — the modal then reads "Server error (N) — please try again." instead of the error's own message (rare: a 403 or a database error at that moment; the waiting results were already lost on an error answer before this story); (b) a series total beyond the integer range typed in the "New series" modal (22-7, accepted Low) answers axum's plain-text 422 — it now reads the generic line instead of the English technical text.

## Tasks

- [x] Story file
- [x] `static/js/feedback-shape.js` (shared: single-entry shape, generic line, dismiss name); `modal.js` Path A items 1–2; `mybibli.js` item 4; bundle key
- [x] `services/locations.rs`: create / update refusals in the request locale; #781 keys
- [x] `routes/catalog_contributors.rs`: messages and form labels in the request locale
- [x] Locales (4 files): #781 copy
- [x] Unit / integration tests; E2E cases; gates

## Dev Agent Record

- **Audit (AC1).** Every Pattern A modal fragment (23, `#modal-slot`) → its Confirm route → each non-2xx answer was read. All are one `.feedback-entry` (`AppError::into_response`, or `feedback_html` with a 4xx: Trash permanent delete 403 / 400; restore and cover repair 409; CSRF 413; maintenance 503). Refusals answered 200 (re-rendered modal, V-code refusals, "already gone") are not concerned. Two exceptions, recorded as D-22-9-4. CSRF rejections keep their retarget and close the modal, as before.
- `static/js/feedback-shape.js` (new, loaded before `modal.js` in `layouts/base.html`): `window.mybibliFeedback.{entryOf, genericErrorText, dismissName}` — the one positive-shape check (exactly one element, a `.feedback-entry`, no text beside it) and the one reader of the `#i18n-bundle` generic line, shared by `modal.js` and `mybibli.js` (the two copies are removed; no English literal left, D-22-9-2).
- `static/js/modal.js` Path A: `detail.error` counts as a failure (item 2); the error region shows the parsed entry, or the generic line for anything else (item 1). Path B (modal closed mid-request) is unchanged (item 5 accepted).
- `static/js/mybibli.js`: `serverFeedbackEntry` and the generic line go through the shared helper; the generic line's dismiss button takes `feedback.dismiss_aria` from the bundle (`src/utils.rs::build_js_i18n_bundle`: new `feedback.dismiss_aria` entry).
- `src/services/locations.rs`: `LocationCreateRefusal` (`key`, `into_app_error(loc)`) words the create refusals and the gone-parent refusal in the request locale; `get_next_available_lcode`, `create_location` and `update_location` take `loc`. `LocationEditError::localized`: `Cycle` → `location.cycle_detected_parent`; `OrganizationalHasVolumes` → `_one` for exactly 1, `_other` (count) otherwise. `src/routes/locations.rs` passes the locale.
- `src/routes/catalog_contributors.rs`: `added_message`, `removed_message`, `internal_error_message`, `ContributorFormTemplate::new(title_id, roles, loc)` (one builder for the two form routes) — all in the request locale. `catalog.rs::session_counter_html` already took it.
- Locales (4 files): `location.cycle_detected_parent` (new), `location.organizational_blocked_has_volumes_one` / `_other` (replace the single key), `feedback.lcode_not_found` (rewritten) — verbatim from the approved table; `location.cycle_detected` kept (D-22-9-3).
- Not in scope, seen: `scan-field.js` and `session-timeout.js` still build a dismiss button named "Dismiss" in English; `services/contributor.rs` and `models/location.rs::get_version` still have `t!()` without a locale (the "wider sweep" the issue mentions).
- Tests — unit: `services::locations` (`create_refusals_follow_the_requested_locale`, `the_cycle_refusal_of_the_edit_form_says_what_to_choose`, `the_organisational_refusal_counts_the_volumes`, `the_unknown_lcode_message_says_what_to_do` — the approved copy pinned in four locales; the trashed-L-code `#[sqlx::test]` asks in French), `routes::catalog_contributors` (`contributor_messages_follow_the_requested_locale`, `contributor_form_labels_follow_the_requested_locale`), `utils` (`js_i18n_bundle_carries_the_feedback_dismiss_name_in_each_locale`). Integration: `location_edit_refusals`, `scan_and_forms_lows` updated to the new copy. E2E: `locations.spec.ts` — a 502 HTML page answering the delete Confirm reads the generic line in the modal, nothing of the page, nothing behind the modal; a network error keeps the modal open with the generic line; `forms-on-form.spec.ts` — the organisational refusal with one volume, then two, each message read under the checkbox.
- Gates: `cargo clippy --all-targets -- -D warnings` clean; lib `services::locations`, `routes::catalog_contributors`, `routes::locations`, `templates_audit`, `utils::tests::js_i18n` — 102 passed; integration `locale_parity::`, `locale_html_safety::`, `location_edit_refusals::`, `location_description::`, `scan_and_forms_lows::`, `tailwind_sources::` — 25 passed; `npx tsc --noEmit` clean; `english-literals.sh`, `modal-confirm-clicks.sh`, `vcode-literals.sh` clean, no `waitForTimeout`; E2E on a reset stack, `CI=true --workers=2`: `locations`, `forms-on-form`, `series-create-from-title`, `series-combobox`, `admin-modal-lifecycle` — 39 passed, no retry. (A first run failed on the new two-volume step: a second volume on the same title opens the CR #300 confirmation — the spec now gives each volume its own title.) The full suites were not run in this story's local gates.

## File List

- `_bmad-output/implementation-artifacts/22-9-drain-the-lows-modals-and-locations.md` (new)
- `static/js/feedback-shape.js` (new)
- `static/js/modal.js`, `static/js/mybibli.js`
- `templates/layouts/base.html`
- `src/utils.rs`
- `src/services/locations.rs`, `src/routes/locations.rs`
- `src/routes/catalog_contributors.rs`
- `locales/en.yml`, `locales/fr.yml`, `locales/de.yml`, `locales/it.yml`
- `tests/location_edit_refusals.rs`, `tests/location_description.rs`, `tests/scan_and_forms_lows.rs`
- `tests/e2e/specs/journeys/locations.spec.ts`, `tests/e2e/specs/journeys/forms-on-form.spec.ts`

## Senior Developer Review (AI)

### Pass 1 — 2026-12-24 (Blind Hunter, Edge Case Hunter, Acceptance Auditor)

Fixed:
- [Medium → defensive, see pass 2] A failed Confirm whose answer kept its `HX-Retarget` would leave the modal open with no message → Path A shows it like any other answer (one entry, else the generic line); E2E case.
- [Medium] Path B (modal closed mid-request) still inserted a foreign body raw into `#feedback-list` → same positive shape (`entryOf`); `mybibli.js` writes the generic line for the rest.
- [Medium] The doc comment of `catalog_contributors.rs` claimed every message of the file in the request locale; the refusals `ContributorService` builds still read the instance language → comment corrected; the wider sweep (also `models/location.rs::get_version`, the "Dismiss" names of `scan-field.js` / `session-timeout.js`) is issue #800 (D12 scopes item 3 to the calls listed).
- [Medium, D-22-9-1] On a network error the modal stays above the connection-lost overlay → recorded in D-22-9-1 for the lead (D12 decided the modal stays open).
- [Low] `inline-form.js` read a network error on an admin Add form as a success (slot hidden, name cleared) → `!detail.error`.
- [Low] "Server error (unknown)" (an English word in a localized line) when no `xhr` → status 0.
- [Low] File List named the old story file.
- [Process] The closing comments on #710 and #781 are posted before the merge.

Accepted (Low): `window.mybibliFeedback` is not guarded (one layout loads both scripts); dismissing the entry shown in the modal leaves the empty alert region until the next submit; the generic line is the only copy for a failed restore / cover-repair Confirm; a navigation aborting a Confirm flashes the line; server-built entries keep `aria-label="Dismiss"` (#701); `location.cycle_detected_parent` also answers a location chosen as its own parent and a chain deeper than the limit (approved copy); the organisational count is read without a lock (accepted in the code since 21-x); call-site locale tests are at helper level; no E2E reads the JS dismiss name nor the new `feedback.lcode_not_found` (unit and router tests do); a `data-modal-lock-while-busy` modal whose request never reaches `afterRequest` stays locked (pre-existing).

### Pass 2 — 2026-12-24

No Medium or High finding. Fixed (Low): the retarget case is defensive only — the maintenance layer already answers a modal Confirm without `HX-Retarget`, no layer sends one today (comments and the E2E comment reworded); a failed Confirm with no `xhr` gets the generic line too. Recorded as issue #802 (P3, pre-existing): under htmx 2 Path B never runs — an error answering a Confirm whose modal was closed meanwhile is shown nowhere — and `lastConfirmFromOurSlot` is not reset after a failure; the Path B comment says so. Accepted (Low): the two locations of the modal-error cases keep fixed L-codes and are not deleted (the spec's convention; the DELETE is mocked).

## Lead approval (Rule #25)

2026-12-24 — the project lead approved D-22-9-1 (as revised by review pass 1), D-22-9-2, D-22-9-3 and D-22-9-4 ("j'approuve ces 4 décisions").
