# Story 21.6: A sturdier E2E suite (closes #760, #723, #713)

Status: ready-for-dev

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

### Completion Notes List

### File List
