# Story 23.9: The agent corrects contributors (#589 part 3, closes #589)

Status: done

## Story

As a librarian,
I want the agent to propose removing a contributor or correcting a role,
so that Uderzo is credited as illustrator.

Acceptance criteria: `epics.md`, story 23.9. Decision: D16. Texts `proposals.contributor_remove` and `proposals.contributor_role` approved with the epic; no other text.

## Design

- `get_title` (MCP and API v1) gives each contributor a `credit_id`: this person in this role on this title. `propose_title_metadata` takes `credits`: `{credit_id, remove: true}` or `{credit_id, role}`, alone or with `fields` and `clear` (`services/credit_corrections.rs`, SQL in `models/credit_correction.rs`).
- One item per correction, `"line": "credit"`, `"field": "contributors"`: the rules of the contributors apply to history and rejection. On the review page a line can be removed, not edited; the accept dialog says what each does.
- Acceptance: the credit must still be the one the agent saw (live, same title, contributor, role), else the proposal is outdated. Removals first, then the new roles; a role the contributor already has is kept once.
- A role is changed by removing the credit and adding the other: the removed row stops the background fetch from crediting the source's author again. That row is purged after 30 days, so `contributors` is also marked hand-edited, and the fetch then adds no author to this title. The re-download asked by hand never writes credits: the mark alone asks for no confirmation.
- The contributor's own record is never touched.

## Interleavings (Rule #22)

Order: proposal → title → contributors (shared, by id) → credits (by id).

| # | Meanwhile | Expected | Test |
|---|---|---|---|
| I1 | The credit was removed, or given to another contributor by a merge | Outdated, nothing written | `a_credit_changed_since_the_filing_outdates_the_proposal` |
| I2 | The contributor went to the Trash | Outdated | same |
| I3 | The contributor is merged into another at the same moment | The two may deadlock (the acceptance holds the title, the merge the contributor); each starts again and both finish: corrected then merged, or merged and the proposal outdated | `a_correction_and_a_merge_of_its_contributor_both_finish` |
| I4 | Another title's credit of the same person is locked | No wait | `a_correction_does_not_lock_the_credits_of_another_title` |
| I5 | The new role is already held, or two credits swap roles | One credit per role, no error | `a_role_already_held_merges_the_credits` |
| I6 | A download runs after the acceptance, before or after the purge | The removed credit does not come back | `credits_are_corrected_and_stay_so` |

### Local gates — 2026-12-27

Clippy 0. Rust: 2199 unit and 1241 integration tests passed. Browser suite: 578 passed, 2 skipped.

## Senior Developer Review (AI)

### Pass 1 — 2026-12-27

One Medium, four Low, all fixed. Medium: a merge of titles (23.6) gave the kept title the corrected list without its mark, so a download could bring the removed credit back; a list chosen in a merge is now marked, and the duplicate's own mark follows. Low: a wait in the E2E test; tests for the rejection and history, a deleted role, a malformed line, and two people swapping roles. German and Italian lines checked.

### Pass 2 — 2026-12-27

No Medium or above. Two Low, fixed: the duplicate's mark alone (equal lists, no choice) has its test; the download reads the mark under the title's lock, so a correction or a merge made while it runs is respected too.
