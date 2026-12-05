# Story 21.3: Series and location forms answer on the form (closes #743, #732)

Status: review

## Story

As a librarian,
I want every refusal of the series and location forms on the form, next to what caused it,
so that I see why my change was not saved, and my typing is not lost.

## Context

Epic 21 (`_bmad-output/planning-artifacts/epics.md`, Story 21.3), decision D5 and its copy, approved by the project lead on 2026-12-05. Epic 20 retrospective action B4. Foundation Rule #3 (a refusal is a user scenario: E2E submits the refused value and asserts the message next to the field).

What exists (read on `main` at `8d76f1b4`):
- **Series form** — `templates/pages/series_form.html`; `src/routes/series.rs`: `edit_series_form` (GET), `update_series` (POST) → `SeriesService::update_series(pool, id, version, …)`; on error, `series_form_refused(...)` re-renders the form with `SeriesFormState` (story 20-3: field refusals — name required, duplicate name, total required, total below owned, total below an expected tome — land under their fields with 422 through `render_series_form(..., StatusCode::UNPROCESSABLE_ENTITY)`). A version conflict still answers today's bare 409 fragment (`error.version_mismatch`) with no page around it (#743). Since 20-3 the edit takes the series row lock first, so a series deleted meanwhile answers the not-found page.
- **Location form** — `src/routes/locations.rs`: `edit_location_page` (GET), `update_location` (POST), `EditFormState`, `render_edit_page(...)`. Story 20-4 re-renders the form (422) only for `description_too_long`; every other refusal of `LocationService::update_location` (`src/services/locations.rs`: `validation.required` for an empty name, `location.invalid_node_type`, `location.cycle_detected`, `location.organizational_blocked_has_volumes`, and the version conflict) comes back as a bare 400 / 409 fragment that HTMX 2 drops unless it reaches `#feedback-list` as one entry (#732). `LocationService` builds those messages with `t!()` **without** the request locale.
- **The 20-2 pattern** for a message above a form: `src/routes/series_expected_tomes.rs::render_form` (look at how its form-level error is placed and rendered).
- #732 comments: on the refused (422) edit page the heading and the tab title show the **typed** name instead of the stored one (`templates/pages/location_edit.html`, `render_edit_page`); the tree readers `LocationModel::find_all_tree` / `find_children` read `description` with `.unwrap_or(None)` instead of `?`.

## Decisions (approved by the project lead, 2026-12-05 — epic 21)

- **D5** — on a version conflict, the series and location forms re-render with the **stored** values and the **new** version, the conflict message **above the form**, status 409; every location refusal (empty name, invalid type, a parent creating a cycle, organisational with volumes) re-renders the form (422) with its message **under its field**, the typed values kept, and the page heading / tab title showing the **stored** name. A series or location deleted meanwhile keeps the not-found page. Field refusal copy is unchanged.
- **Copy (EN / FR approved; DE / IT translated here, reviewed in the PR):**

  | Key | EN | FR |
  |---|---|---|
  | `series.version_conflict` | Your changes were not saved: someone changed this series after you opened the form. The form now shows the latest version; make your change again. | Vos modifications n’ont pas été enregistrées : quelqu’un a modifié cette série après l’ouverture du formulaire. Le formulaire affiche maintenant la dernière version ; refaites votre modification. |
  | `location.version_conflict` | Your changes were not saved: someone changed this location after you opened the form. The form now shows the latest version; make your change again. | Vos modifications n’ont pas été enregistrées : quelqu’un a modifié cet emplacement après l’ouverture du formulaire. Le formulaire affiche maintenant la dernière version ; refaites votre modification. |

  Shown under their fields from now on, copy unchanged: `validation.required`, `location.invalid_node_type`, `location.cycle_detected`, `location.organizational_blocked_has_volumes`.

## Acceptance Criteria

1. Series form, stale version: the form re-renders (status 409) with the stored values, the new version in its hidden field, and `series.version_conflict` above the form (accessible: a `role="alert"` region or the page's existing pattern for form-level errors, as 20-2 does); a second submit from that form succeeds. A series deleted meanwhile still answers the not-found page.
2. Location form, stale version: same as AC1 with `location.version_conflict`.
3. Location form, each refusal — empty name (`validation.required`, under the name field), invalid type (under the type field), a parent that would create a cycle (under the parent field), organisational with volumes (under the organisational checkbox) — re-renders the form with status 422, typed values kept, heading and `<title>` showing the stored name.
4. Every location refusal is rendered in the request locale (`LocationService` takes the locale or returns typed errors the route localizes — prefer typed errors, Rule #9 / one place for copy).
5. `LocationModel::find_all_tree` / `find_children` propagate a decode error (`?`) instead of `.unwrap_or(None)`.
6. Accessibility: each field message is linked to its field (`aria-describedby`) like the 20-3 / 20-4 field errors; focus is not moved by the server answer (Rule #21) — a full-page re-render keeps the browser's default; check the existing pattern and follow it.
7. Tests: unit tests for each refusal's placement (template render or route test); route / DB tests for the conflict re-render (stored values + new version) on both forms and for the locale of the location refusals; an E2E spec `forms-on-form.spec.ts` (its own `specIsbn` id; `VCODE_BLOCKS` entry only if it needs V-codes) that, for both forms, submits each refused value and a stale version (open the form, change the record through a second page or `page.request`, submit the first) and asserts the message next to its field / above the form (Rule #3), on rows the spec creates (Rule #23). Click any modal Confirm after `expectHtmxProcessed`.
8. Locales: the two keys in `locales/{en,fr,de,it}.yml`, each in its own block (`series:` / `location:`); `cargo test --test integration locale_parity::` passes; `touch src/lib.rs` before building after a locale change.
9. `templates_audit` still passes (no inline style/script, no `hx-confirm`, CSRF token in every POST form).

## Dev Notes

### Guardrails

- Rule #25 checklist: no secret written; no clock; no threshold; accessible names start with the visible label; no new URL naming a record.
- Do not touch `render_node_at_depth` / the tree rendering of `src/routes/locations.rs` (story 21-4 owns it) beyond the two model readers of AC5.
- No `cargo fmt` (it reformats the whole repository): write in the surrounding style.
- Station rules (shared machine): every heavy command — first build of this worktree, full `cargo test`, `cargo clippy --all-targets`, `./scripts/e2e-reset.sh`, Playwright — as `flock -w 10800 /tmp/station-heavy.lock mem-guard <command>`, one at a time, after `free -g` shows ≥ 8 GB available. `CARGO_TARGET_DIR=/home/gcorbaz/devel/.wt-targets/21-3`. Rust DB tests on port 3317 (`mybibli-rust-test-db`, already running — reuse it, never stop or recreate it), `DATABASE_URL=mysql://root:root_test@127.0.0.1:3317/mybibli_rust_test`, `SQLX_OFFLINE=true`. E2E stack on 18080 (`E2E_HOST_PORT=18080 ./scripts/e2e-reset.sh` — it now checks the served build stamp itself, story 21-1; `BASE_URL=http://localhost:18080`); bring it down with `docker compose -f tests/e2e/docker-compose.test.yml down -v` when done. Never touch containers named `kesh-*`, ports 3306/3307 or `kesh_*` databases. Install Playwright browsers only with `PLAYWRIGHT_SKIP_BROWSER_GC=1`.
- Run `cargo sqlx prepare` if a `query!` macro changes, and commit `.sqlx/`.

### Couplings (Rule #24)

- `src/routes/locations.rs`: this story owns the update handler and the edit page; 21-4 (next) owns `render_node_at_depth` and rebases on this one.
- Locale blocks `series:` / `location:` only. New E2E spec only; no shared spec edited.

### References

- #743, #732; `_bmad-output/implementation-artifacts/20-3-expected-tomes-consistency.md`, `20-4-location-description.md`, `20-2-series-gap-to-wishlist.md`; `docs/error-message-style.md`.

## Dev Agent Record

### Agent Model Used

Claude Opus 5.5 (`claude-opus-5-5`), Claude Code subagent.

### Debug Log References

- `cargo clippy --all-targets -- -D warnings` (station lock + mem-guard): clean.
- `cargo test --lib -- routes::series routes::locations services::locations services::series models::location templates_audit`: 190 passed, 0 failed.
- `cargo test --test integration -- location_edit_refusals:: location_description:: series_total_tomes:: locale_parity:: expected_tomes_web:: location_delete_modal:: every_test_file`: 53 passed, 0 failed (DB on 3317).
- Neighbouring DB tests `admin_trash_restore:: tome_number:: proposals_page:: proposal_accept_series:: series_delete_modal:: series_`: 180 passed, 0 failed.
- `cargo sqlx prepare --check`: not run — no `query!` macro changed (only dynamic `sqlx::query` readers in `models/location.rs`).
- `cd tests/e2e && npx tsc --noEmit`: clean; `waitForTimeout` grep gate: clean; `vcode-literals.sh`: clean.
- E2E (`E2E_HOST_PORT=18080 ./scripts/e2e-reset.sh`, then `CI=true npx playwright test --workers=2 --no-deps`): `forms-on-form`, `series`, `series-total-tomes`, `series-expected-tomes`, `series-feedback-region`, `locations`, `location-description`, `location-contents`, `location-full-path`, `epic20-smoke` — 48 passed, 0 failed, 0 flaky. Stack brought down afterwards.

### Completion Notes List

- AC1 (#743): `routes/series.rs` — a `VersionMismatch` from `SeriesService::update_series` is answered by `series_version_conflict`: the series re-read (`active_find_by_id`; gone → not-found page), `SeriesFormState::stored` (shared with the edit GET), `series.version_conflict` in `#series-form-error` (`role="alert"`, above the form, the 20-2 expected-tome pattern), status 409, rendered at the GET address. The stale-and-deleted case still answers 404.
- AC2/AC3 (#732): `routes/locations.rs` — `EditFormState` carries one message per field plus `form_error`; `EditFormState::typed` / `place`; every refusal goes through `location_form_refused` (422, typed values, stored row for the heading); the conflict through `location_version_conflict` (409, stored values + `get_version`). A location — or the chosen parent — deleted meanwhile answers the not-found page in the request locale. The template rendering is now a pure `edit_template(...)` (unit tested); the tree rendering (`render_node_at_depth`) is untouched.
- AC3 heading / tab title: the template gets `stored_name`; the heading and the `<title>` read `{edit_title}: {stored_name}`. Before this story the `<title>` held no name at all ("Edit location — mybibli"); the AC asks for the stored name there, so the GET page's tab title now also carries it (see Open questions).
- AC4: `services/locations.rs` — `LocationEditError` (`NameRequired`, `InvalidNodeType`, `Cycle`, `OrganizationalHasVolumes { count }`, `App`) with `field()` / `localized(loc)`; `update_location` and `validate_parent_chain` return it; copy unchanged, now in the request locale.
- AC5: `models/location.rs` — one row mapper `location_from_row` (`?` on every column) used by `find_by_id`, `find_by_label`, `find_all_tree`, `find_children`; `is_organizational` keeps its `unwrap_or(0)` as before in `find_by_id`.
- AC6: each field message is `<p id="edit-<field>-error">` under its control, which carries `aria-invalid` + `aria-describedby`; no `autofocus` on the location form (as its 20-4 description error); the series form keeps its 20-3 autofocus on field refusals and adds none for the conflict.
- AC7: unit tests (placement per refusal, conflict above the form, locale of each refusal); DB tests `tests/location_edit_refusals.rs` (each refusal under its field in English for an English user on a French instance, one French check, conflict re-render + second submit + deleted → 404) and the reworked `series_total_tomes::a_stale_version_re_renders_the_stored_form_and_a_gone_series_is_not_found`; E2E `forms-on-form.spec.ts` (spec id `FO`, `VCODE_BLOCKS` FO = 37, L-codes drawn free in bucket 9, 700–848 / 850–998).
- AC8: `series.version_conflict` and `location.version_conflict` in the four locales (EN/FR as approved; DE/IT translated here, to review in the PR).
- AC9: `templates_audit` passes.

### Open questions

1. Tab title of the location edit page: it now shows the stored name on the GET too ("Edit location: Salon — mybibli"), since the AC asks for the stored name in the `<title>` and the title had no name before. If the lead wants the GET title unchanged, the title block would show the name only on a refusal.
2. A parent location deleted between the form opening and the submit answers the not-found page (unchanged behaviour), not a refusal under the parent field — D5 does not settle it.
3. `forms-on-form.spec.ts` takes V-code block 37 and L-code bucket 9 (700–998): to check against the other epic-21 branches at rebase.

### File List

- `src/routes/series.rs`
- `src/routes/locations.rs`
- `src/services/locations.rs`
- `src/models/location.rs`
- `templates/pages/series_form.html`
- `templates/pages/location_edit.html`
- `locales/en.yml`, `locales/fr.yml`, `locales/de.yml`, `locales/it.yml`
- `tests/location_edit_refusals.rs` (new), `tests/integration.rs`, `tests/location_description.rs`, `tests/series_total_tomes.rs`
- `tests/e2e/specs/journeys/forms-on-form.spec.ts` (new), `tests/e2e/helpers/vcode.ts`
- `_bmad-output/implementation-artifacts/sprint-status.yaml`

### Review pass 1 (2026-12-05)

Independent reviewer: no Medium or High. Lows fixed: (1) the spec's L-code ranges overlapped `epic20-smoke` (800–998) in the same project — now 600–698 / 700–798; (2) the conflict re-render read the row then the version — now the version first, so a save between the two reads meets a new conflict instead of a silent overwrite; (3) the heading regex alternation was ungrouped — grouped; (4) an unlisted typed type made the browser select the first option silently — it is now shown as a selected, disabled first option, so the required select must be chosen again (test `an_unlisted_typed_type_must_be_chosen_again`); (5) the row-mapper comment names `is_organizational`'s default. Gates after the fixes: clippy clean; `routes::locations` + `templates_audit` 60 passed; `location_edit_refusals::` 3 passed; E2E `forms-on-form` + `epic20-smoke` 4 passed (CI=true, 2 workers).

### Decisions on the open questions (project lead, 2026-12-05)

1. The tab title of the location edit page names the stored location on every visit — kept.
2. A parent deleted while the form is open still answers the not-found page — kept.
