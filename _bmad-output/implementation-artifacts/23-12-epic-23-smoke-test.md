# Story 23.12: Epic 23 smoke test (Foundation Rule #7)

Status: in-progress

Acceptance criteria: `epics.md`, story 23.12.

- `epic23-smoke.spec.ts` runs the chain from a blank browser, in the default project: the German page comes from the context's `lang` cookie, so no setting or user shared with other specs changes.
- The steps shared with `title-merge.spec.ts` and `contributor-merge.spec.ts` are in `helpers/merge.ts`.
