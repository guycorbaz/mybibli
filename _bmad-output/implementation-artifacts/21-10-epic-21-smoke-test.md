# Story 21.10: Epic 21 smoke test (Foundation Rule #7)

Status: ready-for-dev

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

### Completion Notes List

### File List
