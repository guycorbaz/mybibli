# Story 21.10: Epic 21 smoke test (Foundation Rule #7)

Status: review

## Story

As the project,
I want one end-to-end journey from a blank browser over what the epic changed,
so that the epic is proven done.

## Context

Epic 21 (`_bmad-output/planning-artifacts/epics.md`, Story 21.10). Test-only story. Branched from story 21-8's branch (lowercase L-codes, D12, not merged yet when this story starts — it will be rebased onto `main` once 21-8 merges). Read the story files of what the journey crosses: `21-3-*.md` (series / location forms answer on the form: conflict above the form, refusals under the field), `21-4-*.md` (location tree count "1 volume" / "N volumes"), `21-2-*.md` (the purge removes cover files — Trash permanent delete removes `<COVERS_DIR>/<id>.jpg`), `21-8-*.md` (lowercase L-code on `/catalog` activates the location), and their specs (`forms-on-form.spec.ts`, `location-tree-count.spec.ts`, `purge-removes-cover.spec.ts`, `scan-and-forms-lows.spec.ts`) for working selectors and helpers. Look at `epic20-smoke.spec.ts` / `epic19-smoke.spec.ts` for the smoke shape.

## Acceptance Criteria

1. A new `tests/e2e/specs/journeys/epic21-smoke.spec.ts`, starting from a blank browser with no injected cookie, `loginAs(page)` (real login), chains:
   a. a series created by the spec, edited in a second tab (second page in the same context, or a second context logged in), then saved from the first: the conflict message shows above the form, the form re-rendered with the latest values;
   b. a location created by the spec, edited with an empty name: the refusal shows under the name field (next to it, not in the global feedback list);
   c. a volume shelved at that location (or at a child it owns) so that its row on `/locations` reads the volume count in full ("1 volume" / "1 volume" in FR — use an EN|FR regex);
   d. a title with a cover created by the spec (upload by hand as `purge-removes-cover.spec.ts` does, or the mock provider's cover), moved to the Trash and permanently deleted through its modal (`confirmModal` / the Trash helper): its `/covers/<id>.jpg` answers 404;
   e. a lowercase L-code (the spec's own location, typed lowercase, e.g. `l0123`) scanned on `/catalog` activates the location (the active-location banner / feedback names it).
2. Rule #23: it asserts only on its own rows (own series name, own L-code, own ISBN via `specIsbn("E2", n)` — `E2` is unused; check — and V-codes from a new block in `VCODE_BLOCKS` via `specVcode`); L-codes in a range no other spec uses (bucket/range check like 21-3/21-4/21-8 did: avoid 300–398, 400–498, 500–598, 600–798, 800–998 and the slot-aware buckets of 21-6; derive from `vcodeSlot()` if the spec must be repeatable).
3. No `waitForTimeout`; `expectHtmxProcessed` before typing into a swapped form; `confirmModal` for every modal Confirm; matchers EN|FR. Passes 21-6's gates (`tests/e2e/english-literals.sh`, `modal-confirm-clicks.sh`, `vcode-literals.sh`, `gates-selftest.sh`) and `npx tsc --noEmit`.
4. If the backup scheduler could hold the backup guard during the permanent delete (the purge then skips the cover file), neutralise it as `purge-removes-cover.spec.ts` does — but a smoke in the shared `chromium` project must not change an instance-wide setting other specs read; if it must, put the spec in its own chained Playwright project like `instance-epic19-smoke`, or rely on a retrying assertion if the skip is transient. Decide, explain in the story.
5. Green under `CI=true npx playwright test --workers=2` (the spec alone with `--no-deps` three times with `--repeat-each` unnecessary — run it 3 times, each after a reset if deterministic data needs it), then once in a full run of all projects, after `./scripts/e2e-reset.sh`.

## Dev Notes

- Station rules (shared machine, mandatory): every heavy command — `./scripts/e2e-reset.sh`, Playwright — as `flock -w 10800 /tmp/station-heavy.lock mem-guard <command>`, one at a time, after `free -g` shows ≥ 8 GB available; reset and run inside one `flock` invocation (`flock -w 10800 /tmp/station-heavy.lock bash -c 'E2E_HOST_PORT=18080 ./scripts/e2e-reset.sh && cd tests/e2e && BASE_URL=http://localhost:18080 CI=true mem-guard npx playwright test --workers=2 …; cd ../.. && docker compose -f tests/e2e/docker-compose.test.yml down -v'`), lock released between runs. Never touch containers named `kesh-*`, ports 3306/3307 or `kesh_*` databases. Playwright browsers only with `PLAYWRIGHT_SKIP_BROWSER_GC=1`; `npm ci` in `tests/e2e` if `node_modules` is missing. Logs in a private directory (`mktemp -d`).

## Dev Agent Record

### Agent Model Used

Claude Opus 5.5 (claude-opus-5-5)

### Completion Notes List

**The journey** (`tests/e2e/specs/journeys/epic21-smoke.spec.ts`, one test, admin): blank context (`clearCookies`) → `loginAs(page)` →
- **AC1a (21-3)** a series of its own; the edit form opened, a second page of the same context saves it under another name, the first page saves: `#series-form-error` (`role="alert"`, conflict copy EN|FR) is visible, its box ends above the form's, and `#series-name` holds the other page's value.
- **AC1b (21-3)** a root location of its own; its edit form saved with a name of spaces (passes the browser's `required`): `#edit-name-error` reads "This field is required" (EN|FR), the field is `aria-invalid` + `aria-describedby="edit-name-error"`, `#feedback-list` does not carry the message; the location page still shows the stored name.
- **AC1e (21-8)** on a fresh `/catalog`, its L-code typed in lowercase (`simulateScan`): a feedback entry and `#guide-strip` name the location.
- **AC1c (21-4)** a new title (ISBN scan) and volume (V-code scan), then the location's L-code scanned: the volume's feedback entry names the location; on `/locations` the row's `[data-volume-count]` reads `1 volume` (the same words in EN and FR) with `data-volume-count="1"`.
- **AC1d (21-2)** a title of its own (`scanTitleWithMetadata`), a cover uploaded by hand (`uploadCoverByHand`, `/covers/<id>.jpg` → 200), deleted to the Trash (`deleteTitleFromPage`), permanently deleted through the type-to-confirm modal (`purgeTitleFromTrash`, `confirmModal`): "Deleted permanently" (EN|FR) and `/covers/<id>.jpg` → 404.

Order differs from the AC letters on purpose: the lowercase activation (e) runs before the shelving (c). A first draft shelved the volume through the batch mode the activation started, and failed: scanning a new title ends the batch mode (`catalog.rs`, "A new title context invalidates both the pending volume label … and the batch shelving mode" — intended behaviour, not a defect). The volume is now shelved by scanning the L-code after the V-code, as `location-tree-count.spec.ts` does. No application behaviour differed from the ACs.

**AC4 decision — own chained project.** The skip is not transient: a permanent delete made while a backup holds the guard leaves the file for good (until the cover check), so a retrying assertion on the 404 cannot help. In `chromium`, parallel specs press "Back up now" (`admin-backups`, `admin-backup-schedule`), and the scheduler holds the guard during each due check. So the spec does what `purge-removes-cover.spec.ts` does — automatic backups off (`backup_interval_hours` = 0) in `beforeAll`, the saved value put back in `afterAll` — and, since that is an instance-wide setting, it runs alone in a new project `instance-epic21-smoke` (`playwright.config.ts`), chained `instance-purge-cover` → `instance-epic21-smoke` → `instance-restore` (not inside `instance-purge-cover`: with `fullyParallel` both files would run at once and put back each other's interval). Alone: `--no-deps`. `setBackupInterval` moved from `purge-removes-cover.spec.ts` to `helpers/backups.ts` (Rule #1), shared by both specs.

**Data (AC2, Rule #23).** Spec id `E2` (unused before; ISBN prefix 9786950…). ISBNs `specIsbn("E2", ((RUN * 4 + slot) % 9000) * 10 + 1 | 2)` (run stamp + attempt slot, as epic20-smoke). V-code `specVcode("E2", 0)`, new block 39 in `VCODE_BLOCKS` (free blocks now 40–48). Series and location names `E2-…-<RUN>-<slot>`. L-code: `freeLcodePair(page, 9, 0, 98)`, i.e. L9000–L9098 — bucket 9 below the ranges taken (location-description 100–299, accessibility-full 300–398, location-tree-count 400–498, scan-and-forms-lows 500–598, forms-on-form 600–798, epic20-smoke 800–998, L9998/L9999 literals); no other spec uses that range, and the draw skips codes /locations already lists. Assertions only on the spec's own series, location, title, volume and cover file.

**AC3.** No `waitForTimeout`; no form swapped by HTMX is typed into by the spec itself (series and location forms are plain POST forms; the swapped Trash filter and modals go through the helpers, which call `expectHtmxProcessed`); every modal Confirm through `confirmModal` (inside the helpers); matchers EN|FR. Gates green: `english-literals.sh`, `modal-confirm-clicks.sh`, `vcode-literals.sh`, `gates-selftest.sh`, the `waitForTimeout` grep, `npx tsc --noEmit`.

**AC5 — runs** (each: `flock -w 10800 /tmp/station-heavy.lock mem-guard` around `E2E_HOST_PORT=18080 ./scripts/e2e-reset.sh` + Playwright `CI=true --workers=2` + `docker compose … down -v`, one at a time):
1. Spec alone `--no-deps`, first draft: failed (3 attempts) on the batch-mode shelving above — spec corrected.
2. Spec alone `--no-deps`, corrected spec (uncommitted tree): 1 passed.
3. Spec alone `--no-deps`, commit f091e5d2: 1 passed.
4. Spec alone `--no-deps`, commit f091e5d2: 1 passed.
5. Full run of all projects, commit f091e5d2: 538 passed, 2 skipped (the two permanently skipped tests: csp-headers report-only, setup-wizard smoke), 0 flaky, 0 failed; the smoke ran between `instance-purge-cover` and `instance-restore`.

### File List

- `tests/e2e/specs/journeys/epic21-smoke.spec.ts` (new)
- `tests/e2e/playwright.config.ts` (project `instance-epic21-smoke`; `instance-restore` now depends on it)
- `tests/e2e/helpers/backups.ts` (`setBackupInterval`, moved from purge-removes-cover)
- `tests/e2e/specs/journeys/purge-removes-cover.spec.ts` (uses the shared helper)
- `tests/e2e/helpers/vcode.ts` (block 39 for `E2`)
- `_bmad-output/implementation-artifacts/sprint-status.yaml` (21-10 → review, `last_updated`)

### Review pass 1

No Medium+. Low 4 fixed (stale project-order comment in `admin-backup-restore.spec.ts`, now points at `playwright.config.ts`). Low 1 and 2 left: the `/locations` "1 volume" assertion already proves the shelving, and the series name proves the latest values. Low 3 (sprint-status header) resolved at the rebase on `main`.
