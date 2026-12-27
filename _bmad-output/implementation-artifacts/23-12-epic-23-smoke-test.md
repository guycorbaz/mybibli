# Story 23.12: Epic 23 smoke test (Foundation Rule #7)

Status: in-progress

Acceptance criteria: `epics.md`, story 23.12.

- `epic23-smoke.spec.ts` runs the chain from a blank browser, in the default project: the language is switched with the menu by a visitor, after signing out, so no setting or user shared with other specs changes.
- The steps shared with `title-merge.spec.ts` and `contributor-merge.spec.ts` are in `helpers/merge.ts`.

## Senior Developer Review (AI)

### Pass 1 — 2026-12-27

One Medium, five Low, all fixed: German now comes from the language menu instead of a cookie set by the test; an ISBN spec id already used by another spec; an assertion that held without the merge; the German page tied to the kept title; a stale comment; the sprint-status line.
