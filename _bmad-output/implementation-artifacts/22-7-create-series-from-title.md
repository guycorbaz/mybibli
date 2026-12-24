# Story 22.7: Create a series from the title page (#789 part 2, closes #789)

Status: ready-for-dev

## Story

As a librarian,
I want to create a missing series without leaving the title,
So that cataloguing the first tome of a new series is one flow.

Epic 22, decision D8 (approved with the epic, 2026-12-23); copy approved with the epic (table "22.6 / 22.7 Series field": `series.search_create`, `series.create_modal_title`, `series.create_modal_confirm`, `series.created_on_title`). Builds on story 22-6 (`static/js/autocomplete.js`, the title page combobox); branched from 22-6 and rebased on `main` once 22-6 is merged (Rule #18).

## Acceptance Criteria

1. **Create option.** When the typed text (2+ characters) names no listed series, the listbox's last option reads `series.search_create` ("Create series “…”", the typed text trimmed). It is reachable with the arrows and Enter like any option, and by mouse.
2. **Modal.** Choosing it opens the UX-DR8 modal in `#modal-slot` (title `series.create_modal_title`, Confirm `series.create_modal_confirm`, Cancel `series.cancel`), served by `GET /title/{id}/series/create?name=` (Librarian+), with the series form fields — name (pre-filled), description, type, total when closed — the same fields as the Series page form (one shared include). The modal inherits the scanner guard, Escape and the focus trap.
3. **Confirm.** `POST /title/{id}/series/create` (Librarian+) creates the series through `SeriesService::create_series`. On success: the modal closes, the combobox shows the new series with its id in the hidden field, a success entry `series.created_on_title` lands in the page's feedback list, and the focus goes to the position field (Rule #21). `POST /series` keeps its redirect for the Series page.
4. **Refusals.** Each series form refusal (name required, name taken, total required for a closed series) shows under its field in the modal, typed values kept, focus on the refused field; nothing is created.
5. **Empty library.** The series form shows on the title page for Librarian+ even when the library has no series (`has_series` / `SeriesModel::any_live` removed).
6. **Focus (Rule #21).** Cancel or Escape closes the modal and returns the focus to the series field.
7. **Tests.** Route tests: the modal GET (pre-filled name, escaped; Anonymous refused), success (series created, `HX-Trigger-After-Swap` carrying `modal-close` and the new series), each refusal (re-rendered modal, values kept, nothing created). E2E: a series created from a title page, the title assigned at a position, read on the series page; a taken name refused in the modal (Rule #3); a case where the position field held focus before opening the modal checks where focus returns (Cancel → the series field, success → the position field).

## Decisions (Rule #25)

D8 and its copy were approved with the epic. Edge cases settled during development, to be approved by the project lead before the merge:

- **D-22-7-1 — when the create option shows.** It shows when no listed series has the typed name, case and accents ignored (the duplicate-name rule of `create_series`) — so it can sit after partial matches ("Astérix" listed, "Asterix le retour" typed → create offered); typing "asterix" when "Astérix" is listed offers no creation.
- **D-22-7-2 — focus.** The modal opens with the focus in the pre-filled name field (not on Cancel: it is a form to fill, as the Trash type-to-confirm input); after a refusal the focus is on the refused field; Cancel / Escape return it to the series field; success sends it to the position field (D8).

## Dev Agent Record

(filled during development)
