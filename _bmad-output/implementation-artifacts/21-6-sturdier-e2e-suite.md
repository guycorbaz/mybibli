# Story 21.6: A sturdier E2E suite (closes #760, #723, #713)

Status: review

## Story

As the maintainer,
I want the E2E helpers language-proof and every modal Confirm clicked once HTMX has wired it,
so that the suite does not fail for reasons unrelated to the code.

## Context

Epic 21 (`_bmad-output/planning-artifacts/epics.md`, Story 21.6), epic 20 retrospective action B1. Read the three issues in full (`gh issue view 760 723 713`) and CLAUDE.md "E2E Test Patterns" (HTMX wait strategies, `expectHtmxProcessed`, selector policy, i18n-aware matchers, data isolation, V-code blocks, Playwright projects). Test-only story: no application code changes, no user-visible copy.

## Acceptance Criteria

1. **#760:** every helper under `tests/e2e/helpers/` selects by id or role, and any text matcher accepts EN and FR (regex naming both). A spec that changes the shared user's language restores it in `afterAll` (fresh context). A CI grep gate in the e2e job (`.github/workflows/_gates.yml`, next to the `waitForTimeout` gate; a script under `tests/e2e/` like `vcode-literals.sh`, runnable locally) refuses English-only string literals in helpers — `getByText("…")`, `getByRole(…, { name: "…" })`, `hasText: "…"`, `toContainText("…")`, `toHaveText("…")` with a plain string — while regexes naming both languages pass. The script has a self-test (a planted helper refused, a bilingual one accepted), run in CI.
2. **#723:** one helper `confirmModal(page)` (in `helpers/`: `expectHtmxProcessed` on `#modal-slot dialog[open] [data-modal-confirm]` + click; optional scope argument if a spec confirms a modal elsewhere) is used by every spec that clicks a `#modal-slot` Confirm (the list in #723, plus any spec added since: grep). Existing local equivalents (`trashVolumeFromTitlePage`, `purgeTitleFromTrash`, …) call it. A grep gate (same script or a sibling) refuses a bare `.click()` on `[data-modal-confirm]` in specs outside the helper.
3. **#713:** the five items fixed — (1) the pending-proposal reads go by id (`/proposals/{id}`); (2) the auto-proposed L-code cases (`accessibility-full.spec.ts`, `locations.spec.ts` #457 case) use their own codes; (3) the false-green branches assert something or go (borrowers delete case through its modal, series "not visible" check, shelving `isVisible({timeout})`, cover-image first-row clicks → own rows, home gaps early return); (4) `vcode-literals.sh` reads single-quoted constants too (with its self-test if it has one, or a planted case checked by hand and recorded); (5) the specs with fixed non-V data are listed in the story file, and those cheap to convert derive their data from `vcodeSlot()`.
4. `npx tsc --noEmit` passes; the `waitForTimeout` gate and `vcode-literals.sh` pass; **three full runs** of the whole suite (all projects) under `CI=true npx playwright test --workers=2` are green with no flaky test, each after `./scripts/e2e-reset.sh` (deterministic V-codes need a reset between runs).

## Dev Notes

- Rule #23 (own rows), Rule #21 untouched (no app change). Never `waitForTimeout`.
- Couplings: specs added by stories 21-2 … 21-8 are on `main` when this story starts (21-8 may merge during it — rebase and sweep its new spec before the final runs).
- Station rules (shared machine, mandatory; another project's agents also use it): every heavy command — `./scripts/e2e-reset.sh`, Playwright, any cargo build — as `flock -w 10800 /tmp/station-heavy.lock mem-guard <command>`, one at a time, after `free -g` shows ≥ 8 GB available; reset and run inside one `flock` invocation (`flock -w 10800 /tmp/station-heavy.lock bash -c 'E2E_HOST_PORT=18080 ./scripts/e2e-reset.sh && cd tests/e2e && BASE_URL=http://localhost:18080 CI=true mem-guard npx playwright test --workers=2; cd ../.. && docker compose -f tests/e2e/docker-compose.test.yml down -v'`); release the lock between the three full runs. `CARGO_TARGET_DIR=/home/gcorbaz/devel/.wt-targets/21-6` if anything compiles. Never touch containers named `kesh-*`, ports 3306/3307 or `kesh_*` databases. Playwright browsers only with `PLAYWRIGHT_SKIP_BROWSER_GC=1`; `npm ci` in `tests/e2e` if `node_modules` is missing. Logs in a private directory (`mktemp -d`).

## Dev Agent Record

### Agent Model Used

Claude Opus 5.5 (`claude-opus-5-5`), Claude Code dev agent.

### Completion Notes List

**AC1 (#760).**
- Helper sweep: the only English-only matchers left were `helpers/loans.ts` (`button:has-text("Return"), button:has-text("Retourner")` in both return helpers) — now `button[hx-get*="/return-modal"]` (language-free attribute). Every other helper already selected by id / role or with EN|FR regexes.
- `helpers/language.ts::restoreUserLanguage(browser, role)` (fresh context, login, `POST /language`). Called in `afterAll` of the three specs that store a seeded user's language: `language-toggle` (librarian), `security/csrf` (admin), `admin-system-settings` (admin; its comment "admin stays fr" removed). The seeded value is NULL, which the app cannot store again; the restore stores `en`, which reads the same as NULL for Playwright's default `en-US` context (`Accept-Language` decides when the preference is NULL).
- Gate `tests/e2e/english-literals.sh [root]` (perl over each helper file, comment lines ignored): refuses a string literal holding a letter as the text of `getByText` / `getByLabel` / `getByPlaceholder` / `getByTitle` / `toContainText` / `toHaveText` / `getByRole(…, { name })` / `hasText`, and `:has-text(…)` / `text=…` inside a selector; regexes, variables, interpolations (`` `text=${name}` ``) and letterless literals (`"99+"`) pass. Wired in `_gates.yml` (e2e job) next to the `waitForTimeout` gate.

**AC2 (#723).**
- `helpers/modal.ts::confirmModal(page, scope?)` — `expectHtmxProcessed` on `[data-modal-confirm]` of `#modal-slot dialog[open]` (or `scope`), then click. Also `confirmAdminModal(page)` for the Pattern B modals of `#admin-modal-slot` (ref-data delete, API-key revoke): their forms have `method="POST"` + `action` and no `[data-modal-confirm]`, so a click before the wiring is a native POST.
- Used by every spec / helper that confirms a modal: the 20 specs of #723 and every later one found by grep (the gate first found 63 bare clicks: 56 in 37 specs, 7 in 3 helpers — all converted; role-based Confirm clicks in `catalog-volume`, `catalog-phantom-volume-confirm`, `title-detail-volumes`, `admin-labels`, `admin-reference-data`, `admin-modal-lifecycle` too). Helpers `trashVolumeFromTitlePage`, `uploadCoverByHand`, `deleteTitleFromPage`, `purgeTitleFromTrash`, `scanTitleAndVolume`'s phantom confirm, `returnLoanFrom*`, `acceptFromDetail`, `revokeApiKey` call them.
- `catalog-volume`'s `dismissPhantomConfirm` probed the modal with `isVisible({ timeout })` (does not wait, #458): replaced by `confirmAnotherCopy`, which awaits the modal (it always opens there) and the second volume's success entry.
- Gate `tests/e2e/modal-confirm-clicks.sh [root]`: in specs and helpers (`helpers/modal.ts` aside), refuses a `.click(` in a statement naming `data-modal-confirm` (multi-line statements included), a `.click(` on a variable bound to such a locator in the same file, and the same for an `#admin-modal-slot … type="submit"` locator. Wired in `_gates.yml`. Limit: a Confirm reached by role (`dialog.getByRole("button", { name: CONFIRM })`) is not seen by the grep; none is left.

**Gate self-test.** `tests/e2e/gates-selftest.sh` plants files in a throwaway tree and checks each gate's verdict: 20 cases at first (39 after review pass 1) (8 english-literals, 6 modal-confirm-clicks, 6 vcode-literals), each offence refused with its file named, each compliant file accepted. Run in CI (`_gates.yml`, "Self-test of the E2E grep gates"). Locally: 20 cases, 0 wrong verdicts.

**AC3 (#713).**
1. Pending-proposal reads: `helpers/proposals.ts::proposalListRow(page, id, query)` follows the list's `rel="next"` links until the row is there (a row only moves to later pages). `proposals-epic12-smoke` (list checks of 12.4 through it; 12.2 now opens `/proposals/{metaId}` and checks it is still pending), `epic13-smoke`, and the same pattern found in `proposals-review` (two reads) and `proposals-access` (`status=all`).
2. Auto-proposed L-code: `accessibility-full` still checks the form pre-fills a valid code, then types its own (`freeLcodePair(page, 9, 300, 398)`); the #457 case in `locations` is now the only spec taking the proposed code (no other spec types a code below L1000, so nothing races it); its names carry a per-run suffix so a retry never matches the first attempt's rows.
3. False-green branches: `borrowers` delete case goes through its modal (`confirmModal`), then checks the search no longer finds the borrower and `/borrower/{id}` answers 404; `series` delete checks `/series/{id}` answers 404 (instead of "not on page 1 of a paginated list"); `shelving` (undo and volume-count tests) reach the location page by its L-code (`helpers/locations.ts::locationIdByLcode`, via `/scan?code=`) and assert the heading and the volume absent / listed; `cover-image` tests 2–3 open their own title (scan + `uploadCoverByHand`; scan + placeholder with its EN|FR accessible name) instead of the library's first row; `home` gaps test seeds its own closed series of 3 tomes and asserts the tag instead of returning early. Also `location-contents` (`if (id)` branches → by L-code, EN|FR breadcrumb name and empty-state copy).
4. `vcode-literals.sh` reads `specVcode('XX'` and `const SPEC… = 'XX'` too, and takes an optional root (for the self-test). Checked: the committed old script exits 0 on a planted single-quoted duplicate, the new one exits 1 (also self-test cases).
5. `helpers/vcode.ts::slotName(base)` (`base (slot)`) and `slotLcode(bucket, seq, stride = 100)`. Converted (each name / code / ISBN is created and used inside one test): borrower names in `borrowers`, `borrower-loans`, `loan-returns`, `loans`, `mobile-datatable-cards`; locations of `shelving` (names + `slotLcode(1, …)`), `catalog-volume` (names, `slotLcode(3, …)`, the shelve test's ISBN), `location-contents` (names, `slotLcode(4, …)`); `cover-image` ISBNs. Not converted, with the reason:
   - fixed ISBN (`specIsbn(id, literal)`) shared by several tests of the file or set at module level — a slot-derived ISBN would break the retry of a test relying on an earlier test's title: admin-cover-check, admin-health-label-watermarks, borrower-loans, browse-toggle, bulk-cover-refetch, catalog-contributor, catalog-isbn-separators, catalog-metadata, catalog-phantom-volume-confirm, catalog-title, catalog-volume (except the shelve test), classification-fieldset, contributor-live-name, cover-fallbacks, cover-upload-limits, cross-cutting, date-added, dewey-code, entity-labels, epic2-smoke, form-refusals, home, html-description, labels-page, loan-returns, loans, login-smoke, mcp-cover-proposal, mcp-endpoint, mcp-gaps-tools, mcp-metadata-proposal, mcp-proposal-history, mcp-read-tools, mcp-series-proposals, media-type-scanning, metadata-cover-proposal-accept, metadata-editing, mobile-datatable-cards, navbar-hamburger, purge-removes-cover, scan-duplicates-existing-label, scanner-guard, security/csrf, security/session-dead-cookie, series, series-selector-recent-table, shelving, sidebar, title-cover-upload-cta, title-id-search, title-volume-add, vcode-label-recovery;
   - real (mock-known) ISBNs, fixed by design: borrower-delete-modal, catalog-loc-sru, catalog-marc-zones, cover-image (test 1), epic2-smoke, loan-returns, locations, mcp-metadata-proposal, metadata-diagnosis, provider-chain, scanner-guard, title-edit-no-metadata, title-volume-add;
   - fixed L-codes: `locations` (bucket 5, codes L5001–L5716: no room for slots without renumbering the file), `dewey-code` (L5801, tied to its fixed ISBNs), `epic2-smoke` (L2001–L2003, names matched as substrings in several selectors), `admin-health-label-watermarks` (L7489, reused by `ensureLocation`), `highest-label-codes` (L9998, must stay the highest).

**AC4.** See "Gates" below.

**Gates.**
- `npx tsc --noEmit`: clean.
- `waitForTimeout` grep gate: no hit.
- `vcode-literals.sh`, `english-literals.sh`, `modal-confirm-clicks.sh`: exit 0; `gates-selftest.sh`: 20 cases, 0 wrong verdicts.
- Targeted run (the 51 changed specs of the `chromium` project, `--no-deps`, after a reset): 239 passed, 0 failed, 0 flaky.
- Full runs (all projects, `CI=true npx playwright test --workers=2`, each after `./scripts/e2e-reset.sh`, on port 18080):
  - Run 1: 534 tests, 532 passed, 2 skipped (the two deliberate `test.skip`s: `csp-headers` report-only, `setup-wizard` smoke), 0 failed, 0 flaky, exit 0 (4.0 min).
  - Run 2: 534 tests, 532 passed, 2 skipped, 0 failed, 0 flaky, exit 0 (4.0 min).
  - Run 3: 534 tests, 532 passed, 2 skipped, 0 failed, 0 flaky, exit 0 (3.9 min).
  - A first attempt at run 3 never ran a test: the reset's `docker compose up` stopped on "container e2e-db-1 is unhealthy" (the station was loaded by another project's jobs); the stack was taken down and run 3 started again from a reset. No test failed or flaked in any run, so the count was not restarted.

**Open questions / observations (no app change made).**
- `templates/components/cover.html` writes the cover image's `alt` as a literal "Cover of {title}" in every language, while `cover.alt_text` exists in the locales — visible (screen-reader) text not translated. For the project lead (21-4 scope?).
- Other `isVisible({ timeout })` probes (no wait) remain outside #713's list: `loan-returns` (3, false-green branches), and the page-count probes of `classification-fieldset`, `metadata-editing` (2), `typed-upc-warning`, `dewey-code` (2). Candidates for a follow-up issue.
- `home.spec.ts` "Stats by genre" test still returns early on a library without genres (same pattern as the gaps test, not in #713).
- During `language-toggle`'s own run the librarian is stored in French (its baseline); parallel specs logging in as librarian then see French. Helpers are now language-proof; a spec-level English-only matcher would still be exposed. Moving the spec to its own chained project would remove the window (not done: a config change beyond the AC).

### Review pass 1 (no Medium+; Lows fixed)

- L1 `proposalListRow`: a row can also move to an earlier page (a newer pending proposal decided meanwhile): a walk that misses it starts once more from page 1; comment fixed.
- L2 `modal-confirm-clicks.sh` rewritten: activations `.click(` / `.dblclick(` / `.press(` / `.tap(` / `.dispatchEvent(`; a constant holding a `[data-modal-confirm]` selector (`page.locator(CONFIRM).click()`); a name bound to an `#admin-modal-slot` dialog then `.locator('button[type="submit"]')` activated; a use refers to the nearest binding of its name above it, so a name reused for a non-modal button in another test is not flagged.
- L3 `english-literals.sh` rewritten: `text=` anywhere in a string (`li >> text=Edit`), unquoted `:has-text(Edit)`, `new RegExp("…")` from a one-language string (no `|`), arrays given to `toHaveText` / `toContainText`, `getByAltText`. Both gates read the source through `tests/e2e/gate-lib.pl` (new): comments — trailing `//` and `/* */` bodies included — and regex-literal bodies blanked, so a quote inside a regex (`/Nom d'utilisateur/`) no longer shifts string reading.
- L4 `security/csrf.spec.ts` "FR locale…": the `lang=fr` cookie is set after `loginAs` (from `baseURL`), and the page is checked to be French before the assertion; `language-toggle.spec.ts`: the "clean baseline BEFORE each…" comment is back above its `beforeEach`.
- L5 `home.spec.ts` gaps test submits through `#series-form-submit`.
- L6 `cover-image.spec.ts`: ISBN bases 1000 / 2000 + slot (no overlap between its tests); test 2 renamed "title detail page shows an uploaded cover".
- L7 the three gates (`vcode-literals.sh` too) refuse a root missing `specs/` or `helpers/`, or one where no `.ts` file was read.
- Nit: the four grep-gate steps (vcode-literals + the three new ones) run before "Build and start E2E stack" in `_gates.yml`.
- Gates after the fixes: `npx tsc --noEmit` clean; `waitForTimeout` gate clean; `vcode-literals.sh`, `english-literals.sh`, `modal-confirm-clicks.sh` exit 0; `gates-selftest.sh` 39 cases, 0 wrong verdicts (new cases for every L2 / L3 / L7 item). Targeted run (reset, `CI=true --workers=2 --no-deps`: proposals-epic12-smoke, epic13-smoke, proposals-review, proposals-access, security/csrf, language-toggle, home, cover-image): 36 passed, 0 failed, 0 flaky. No new full run (as asked).

### File List

- `.github/workflows/_gates.yml` — three new steps in the e2e job.
- `tests/e2e/english-literals.sh`, `tests/e2e/modal-confirm-clicks.sh`, `tests/e2e/gates-selftest.sh`, `tests/e2e/gate-lib.pl` — new.
- `tests/e2e/vcode-literals.sh` — single quotes, optional root.
- `tests/e2e/helpers/modal.ts`, `tests/e2e/helpers/language.ts` — new.
- `tests/e2e/helpers/{api-keys,catalog,loans,locations,proposals,vcode}.ts`.
- `tests/e2e/specs/accessibility-full.spec.ts`, `tests/e2e/specs/security/csrf.spec.ts`.
- `tests/e2e/specs/journeys/`: admin-backup-restore, admin-cover-check, admin-labels, admin-modal-lifecycle, admin-permanent-delete, admin-reference-data, admin-skills, admin-smoke, admin-system-settings, admin-trash-restore, borrower-delete-modal, borrower-loans, borrowers, catalog-contributor, catalog-phantom-volume-confirm, catalog-volume, contributor-live-name, cover-image, cover-upload-limits, epic13-smoke, epic18-smoke, epic19-smoke, epic20-smoke, home, language-toggle, loan-returns, loans, location-contents, locations, metadata-cover-proposal-accept, mobile-datatable-cards, proposals-access, proposals-epic12-smoke, proposals-review, saved-searches, series-expected-tomes, series-feedback-region, series-gap-wishlist, series-proposal-accept, series-proposal-edit, series-total-tomes, series-update-proposal, series, shelving, sidebar, title-detail-volumes, title-id-search, title-volume-add, vcode-label-recovery, volume-move, wishlist-remove, wishlist (`.spec.ts`).
- `_bmad-output/implementation-artifacts/21-6-sturdier-e2e-suite.md`, `_bmad-output/implementation-artifacts/sprint-status.yaml`.
