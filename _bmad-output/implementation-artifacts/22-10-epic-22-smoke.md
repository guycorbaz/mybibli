# Story 22.10: Epic 22 smoke test (Foundation Rule #7)

Status: review

## Story

As the project,
I want one end-to-end journey from a blank browser over what the epic changed,
So that the epic is proven done.

Epic 22, Foundation Rule #7. A test-only story: no application code, no copy, no visible decision (Rule #25: nothing to approve). Branched from `story/22-8-cover-alt-and-manual-truth` (the journey reads the localized cover `alt` that 22-8 adds); rebased on `main` once 22-8 is merged (Rule #18).

## Acceptance Criteria

1. **Journey.** From a blank browser with no injected cookie, `tests/e2e/specs/journeys/epic22-smoke.spec.ts` chains: `loginAs` → a title scanned by the spec → on its page, part of a missing series name typed in the series field → "Create series “…”" chosen, the series created in the modal → the title assigned at position 1 → the series page lists the title → the title page's cover reads its `alt` in the user's language.
2. **Own rows only (Rule #23).** The spec asserts only on the title, the series and the cover it creates; its ISBN comes from its own `specIsbn` id.
3. **No `waitForTimeout`**; the modal's Confirm goes through `confirmModal`; text matchers accept English and French.
4. **Green under `CI=true npx playwright test --workers=2`**, and repeatable on one stack without a reset. If it fails, the epic is not done.

## Tasks / Subtasks

- [x] Pick an unused `specIsbn` id: "E1" (no other spec or helper uses it; no V-code is created, so no block in `helpers/vcode.ts`).
- [x] Write `epic22-smoke.spec.ts` (AC1–AC3) on the model of `series-create-from-title.spec.ts`, `cover-image.spec.ts` and `epic21-smoke.spec.ts`.
- [x] Keep it in the default `chromium` project: it changes no instance-wide setting (`playwright.config.ts` untouched).
- [x] Gates: `npx tsc --noEmit`, `english-literals.sh`, `modal-confirm-clicks.sh`, `vcode-literals.sh`, the `waitForTimeout` grep.
- [x] Run it on a reset stack with `CI=true --workers=2`, then again with `--repeat-each=3 --retries=0` on the same stack (AC4).

## Dev Agent Record

- `tests/e2e/specs/journeys/epic22-smoke.spec.ts` (new), one test, librarian role (the lowest role the journey needs):
  1. `context.clearCookies()` then `loginAs(page, "librarian")` — a real login from a blank context.
  2. `scanTitleWithMetadata(page, isbn)` — the spec's own title, scanned on `/catalog`; the helper ends on its page.
  3. The start of a run-stamped series name typed in `#assign-series` (22-6); the listbox's only option is the create option and the status line reads "No series matches".
  4. Arrow down + Enter on the create option opens the "New series" modal with the typed text in `#series-name`, focused (22-7); the name is completed there and the modal confirmed through `confirmModal`.
  5. The field holds the new series, its id is in `#assign-series-id`, the focus is on `#assign-position`, the feedback list names the series.
  6. Position 1 submitted; the title page links to the series.
  7. The link opens the series page: its `h1` is the series name and it links to `/title/<id>`.
  8. `uploadCoverByHand` puts a cover on the title; `img[src*="/covers/<id>.jpg"]` has an `alt` matching `/^(Cover of|Couverture de) .+/` (22-8), and the page still shows the series link.
- Data: the ISBN is `specIsbn("E1", (RUN * 4 + slot) % 100000)` and the series name `E1-<RUN>-<slot> Série du parcours` (`RUN` = the epoch second modulo 20000, as in the epic 21 smoke; `slot` = `vcodeSlot()`, the attempt's slot), so a re-run, a retry and `--repeat-each` create new rows on the same stack.
- The cover is uploaded by hand because the mock metadata server gives a synthetic ISBN no cover; the anonymous English / French readers stay with `cover-image.spec.ts` (22-8) — the smoke reads the logged-in user's language only.
- Gates: `npx tsc --noEmit` clean; `english-literals.sh`, `modal-confirm-clicks.sh`, `vcode-literals.sh` exit 0; no `waitForTimeout(` under `tests/e2e/specs` or `tests/e2e/helpers`. No Rust change, so no cargo gate.
- Runs: see "Test runs" below.

## Test runs

Both on the shared E2E stack (port 18080), under the station lock and `mem-guard`, build `24ee7536…-dirty` (22-8's head plus this story), 2026-12-24:

- After `./scripts/e2e-reset.sh`: `CI=true npx playwright test --no-deps --workers=2 specs/journeys/epic22-smoke.spec.ts` → **1 passed** (2.5 s), no retry.
- Same stack, no reset: the same command with `--repeat-each=3 --retries=0` → **3 passed** (5.3 s, 2 workers).

## File List

- `tests/e2e/specs/journeys/epic22-smoke.spec.ts` (new)
- `_bmad-output/implementation-artifacts/22-10-epic-22-smoke.md` (new)
- `_bmad-output/implementation-artifacts/sprint-status.yaml` (the 22-10 line)

## Senior Developer Review (AI)

### Pass 1 — 2026-12-24

No Medium or High finding. Fixed (Low): the alt is now checked against the page's own language (`html[lang]`: en → "Cover of", fr → "Couverture de"); position 1 is asserted on the title page; the create option is asserted to be the listbox's only option; the series name carries `Date.now()` (no wrap); ISBN stride 5 (slots 0–4 never meet a neighbouring second). Remaining (process): the full suite runs on the rebased branch before the push.
