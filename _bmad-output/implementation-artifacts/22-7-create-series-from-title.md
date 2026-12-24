# Story 22.7: Create a series from the title page (#789 part 2, closes #789)

Status: done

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

- **D-22-7-3 — the focus case of AC7.** The position field cannot hold the focus while the list is open (leaving the series field closes it), so "the position field held focus before opening the modal" cannot happen; the journeys check the focus from the series field instead: back to it on Cancel and on Escape, on to the position field on success.

## Dev Agent Record

- `templates/components/series_fields.html` (new): the Series page form's fields, read as `fields.*` (`routes::series::SeriesFields`, built by `series_fields(loc, form, focus_attr, name_by_default)`); `pages/series_form.html` includes it; `fragments/series_fields_fragment.html` renders it alone for the modal. `focus_attrs` (pure, unit tested) puts `autofocus` (page) or `data-modal-default-focus` (modal) on the refused field, else on the name in the modal.
- `src/routes/title_series_create.rs` (new): `GET /title/{id}/series/create?name=` (modal, name trimmed and pre-filled) and `POST /title/{id}/series/create` (`SeriesService::create_series`; refusal → the modal again, 200, values kept, message under its field; success → `HX-Reswap: none`, the `series.created_on_title` entry appended to `#feedback-list` out of band, `HX-Trigger-After-Swap` `{"series-created": {id, name}, "modal-close": null}` in that order). Template `fragments/title_series_create_modal.html` (UX-DR8 macro, `#modal-slot`).
- `src/middleware/htmx.rs`: `into_response_with_hx_trigger_after_swap_events` (ordered events), `trigger_events_json`, `ascii_json` (non-ASCII as `\uXXXX`, a header is read as Latin-1); unit tests.
- `static/js/autocomplete.js`: the create option (`data-label-create`, `data-autocomplete-create-url`), shown when no listed name equals the typed text (`localeCompare`, base sensitivity — D-22-7-1); choosing it marks the field as the modal's trigger and opens the modal (`htmx.ajax`); `data-autocomplete-created-event` / `-created-focus`: the new series fills the field, then the position field takes the focus after the modal closed.
- `static/js/mybibli.js`: the series type toggle is delegated (the fields now also arrive in a swapped modal).
- `src/routes/titles.rs` / `title_detail.html`: the form shows without any series (`has_series`, `SeriesModel::any_live` and its test removed); the create attributes on `#assign-series`.
- Locales: `series.search_create`, `create_modal_title`, `create_modal_confirm`, `created_on_title` (approved copy), 4 files.
- Tests: `tests/title_series_create.rs` (5: modal pre-fill escaped and focus, Anonymous, success headers + entry + row, the four refusals with values kept and focus, the field without any series); `series-create-from-title.spec.ts` (create by keyboard → modal → Confirm → field filled, position focused, assigned, read on the series page; a taken name refused in the modal, Cancel → focus back on the series field; an exact name offers no creation).
- AC7's focus case: the position field cannot hold the focus while the list is open (leaving the series field closes it), so the two journeys check where the focus goes from the series field: back to it on Cancel, on to the position field on success.
- Gates: clippy `--all-targets` clean; `title_series_create`, `series_search_by_name`, `locale_parity`, `series_empty_state` and lib `routes::series`, `middleware::htmx`, `templates_audit`, `routes::titles` green; tsc and grep gates clean; 5 series specs, 18 passed on a reset stack.

## Senior Developer Review (AI)

### Pass 1 — 2026-12-24 (Blind Hunter, Edge Case Hunter, Acceptance Auditor)

Fixed:
- [Medium] The series field stayed a modal trigger after the first opening (and stayed "pressed" when the GET failed): a later modal of the page (CR #300 volume confirmation, delete, move) gave the focus back to the series field — a scanner burst would then land there (Rule #21) → the field is a trigger for that opening only (`data-modal-trigger` / `data-pressed` removed once the request settles).
- [Medium] Confirm then Cancel / Escape before the answer: a refusal reopened a cancelled modal (no trigger, focus to `body`), a success closed whatever modal was open by then → the modal carries `data-modal-lock-while-busy` (Cancel, Escape and the backdrop wait for the answer, as the restore modal).
- [Low] `ascii_json` left DEL raw, which a header refuses (the success events would be lost) → every ASCII control character is escaped; unit test.
- [Low] The routes accepted a missing or trashed title → 404 (`require_live_title`); a direct visit to the modal URL goes to the title page (303); route test.
- [Low] The create option's name comparison followed the browser's language → the root collation (`Intl.Collator("und", {sensitivity: "base"})`).
- [Low] AC6's Escape was untested → E2E case (and the field is no longer a trigger afterwards).
- [Low] AC7's focus case differs from the AC as written → recorded as D-22-7-3 for the lead.

Accepted without code:
- [Low] While the modal is open, the combobox carries `aria-expanded="true"` (modal.js marks its trigger; the page behind is inert, the value is reset on close).
- [Low] A total beyond `i32` or `1e3` gets axum's form rejection text in the modal's error region — the Series page form behaves the same way (shared `CreateSeriesForm`).
- [Low] A one-character series name cannot be created from the title page (D7's 2-character minimum); the Series page creates it.
- [Low] When more than 15 series match, an exact name outside the list may still offer the create option; the server refuses the duplicate in the modal.
- [Low] An unknown `series_type` reads as open, as on the Series page.
- [Low] The position field takes the focus through `setTimeout` after `modal-close` (both events are dispatched in one htmx callback, in the server's order; route test pins the order).
- [Low] Copy nit (button name unquoted in `created_on_title`): approved copy, unchanged.

### Pass 2 — 2026-12-24

No Medium or High finding. Fixed (Low):
- The modal GET had no source of its own: a request in flight on `body` (the session keepalive) would queue it and drop the trigger before the modal landed → `source: input`.
- The collator comment overclaimed ("und" may fall back to the browser's locale) → reworded.
- The E2E checked only that the trigger attribute was gone → it now opens another modal of the page (cover upload) after a click in the series field and checks that closing it does not send the focus to the series field (Rule #21).

Accepted (Low): a non-HTMX POST to the create route answers a bare fragment (no UI path posts it so); a stalled POST keeps the modal locked until the server answers (the restore modal's trade-off); typing in the field while the modal GET is in flight can leave a list behind the modal (cosmetic). German and Italian lines identical to the approved table.

## Lead approval (Rule #25)

2026-12-24 — the project lead approved D-22-7-1, D-22-7-2 and D-22-7-3 as written ("oui").
