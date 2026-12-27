# Story 23.8: The agent proposes to clear a field (#589 part 2)

Status: done

## Story

As a librarian,
I want the agent to propose emptying a wrong subtitle,
so that wrong data can leave the catalogue.

Acceptance criteria: `epics.md`, story 23.8. Decision: D15. Text `proposals.will_clear` approved with the epic.

## Design

- `propose_title_metadata` takes a list `clear` beside `fields` (either may be left out, not both). Clearable: subtitle, description, publisher, publication year, Dewey code, page count (`services/metadata_clearing.rs`). Refused with the other field errors: another field, a field already empty, a field both set and emptied; a `null` in `fields` stays a refusal.
- One item per field, in the fixed field order: `"proposed": null, "clear": true`, with the value that goes in `current`. A null without `clear`, or `clear` on another field, is a malformed proposal at acceptance (positive shape).
- Review: "will be emptied" beside the value that goes. The line can be removed, not edited.
- Acceptance: same staleness per field; the column becomes NULL and the field is marked hand-edited, so no download fills it again. A re-download asked by hand still offers the source's value, for the librarian to choose.
- A rejection blocks the field as for any metadata proposal, whether it was to be set or emptied.

No new lock: same rows, same order as story 23.7.

### Local gates — 2026-12-27

Clippy 0. Rust: 2196 unit and 1234 integration tests passed. Browser suite: 577 passed, 2 skipped.

## Senior Developer Review (AI)

### Pass 1 — 2026-12-27

No High, no Medium. Four Low: the accept dialog names the fields that will be emptied (approved text reused); the guard against a malformed stored item is tested; the tool description says when an already empty field is refused; the manual's sentence "never empties" is named in story 23.13. Kept: the success message lists the fields without saying which were emptied. German and Italian lines checked.
