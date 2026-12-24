# Story 22.9: Drain the Lows — modals and locations (closes #710, #781)

Status: in-progress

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

- **D-22-9-1 — the generic line on a network error (pending the lead's approval).** htmx gives status `0` for a network error, a timeout or an abort. With no new copy allowed (D12), the modal then reads the existing generic line with that status — "Server error (0) — please try again." A network drop also raises the connection-lost overlay, as before.
- **D-22-9-2 — no English text left in JS (pending the lead's approval).** The generic line and its dismiss name come from the `#i18n-bundle` island every `layouts/base.html` page carries. If the island were missing or unreadable (no page ships that way), the line shows the status number alone and the dismiss button keeps its visible "×" as its name — language-neutral, instead of the English "Server error (N)" / "Dismiss".
- **D-22-9-3 — `location.cycle_detected` has no reader today (pending the lead's approval).** D13 keeps this key "for the move action"; mybibli has no separate move action today (a location's parent changes on the edit form only), so after this story no code reads the key. It is kept, unchanged, in the four locale files as D13 says.

## Tasks

- [x] Story file
- [ ] `static/js/feedback-shape.js` (shared: single-entry shape, generic line, dismiss name); `modal.js` Path A items 1–2; `mybibli.js` item 4; bundle key
- [ ] `services/locations.rs`: create / update refusals in the request locale; #781 keys
- [ ] `routes/catalog_contributors.rs`: messages and form labels in the request locale
- [ ] Locales (4 files): #781 copy
- [ ] Unit / integration tests; E2E cases; gates

## Dev Agent Record

(filled at implementation)

## File List

(filled at implementation)
