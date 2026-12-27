# Story 23.11: The agent proposes merges (#591 part 5, closes #591)

Status: done

## Story

As an administrator,
I want the agent to point out records entered twice,
so that I only have to compare and decide.

Acceptance criteria: `epics.md`, story 23.11. Decisions: D3, D6, D7, D13. Texts `proposals.kind_merge` and `proposals.merge_admin_only` approved with the epic; no other text.

## Design

- One kind, `merge`, for titles and contributors (`services/merge_proposals.rs`); two MCP tools, `propose_title_merge` and `propose_contributor_merge`. Two items, `merge_kept` then `merge_duplicate`, each targeting its record; new target table `contributors`.
- The agent names the pair only. Filing applies the rules of the merge pages (same record, different codes, media types) and refuses a pair already pending, or rejected within the delay, in either direction (key `merge:<table>/<lowest>+<highest>`).
- The proposal's page includes the comparison of 23.4 / 23.5 (the same components), with the proposal's id and version. "Merge" goes through the same confirmation and the same routes; the merge itself records the acceptance, in its transaction. The general accept action never applies to this kind.
- A librarian sees both records and the reason, without choice or button; every decision route answers 403 (`require_decider`).
- A record whose `version` moved since the filing outdates the proposal. After a merge, whatever its origin, the proposals pending on the absorbed record are outdated.

## Interleavings (Rule #22)

Order: proposal → its items → the merge's own locks (series → titles → credits; contributors → credits).

| # | Meanwhile | Expected | Test |
|---|---|---|---|
| I1 | A record was changed since the filing, before or after the page was shown | Outdated, nothing merged | `a_record_changed_since_the_filing_outdates_the_proposal`, I7 |
| I2 | The chosen name belongs to a third contributor | Refused, still pending | `a_merge_that_does_not_happen_decides_nothing` |
| I3 | The form names another pair than the proposal | Refused, still pending | same |
| I4 | The pair is merged by hand | Outdated | `a_merge_by_hand_outdates_the_proposal` |
| I5 | Two administrators accept at once | One merge, one refusal | `two_decisions_at_once_give_one` |
| I6 | One accepts, one rejects | A merge or a rejection, never both | same |
| I7 | Another proposal on the duplicate is accepted at the same moment | Both end; the second one is outdated | `a_merge_and_another_acceptance_on_the_title_both_end` |
| I8 | A proposal on other records is locked | No wait | `a_merge_does_not_lock_proposals_of_another_pair` |
| I9 | The page is opened while a decision on the same record updates the items | The page tries again after the deadlock, and shows it outdated | `a_page_opened_during_a_decision_on_the_record_shows_it_outdated` |

### Local gates — 2026-12-27

Clippy 0. Rust: 2205 unit and 1254 integration tests passed. Browser suite: 580 passed, 2 skipped.

## Senior Developer Review (AI)

### Pass 1 — 2026-12-27

No High. Security verdict: acceptable, no vulnerability.

- [Medium] A pending merge whose record went to the Trash could only be rejected, which blocked the pair → outdated when its page is opened, and under the merge's locks.
- [Medium] The page of a proposal already outdated offered every choice, then refused → same fix: it shows "outdated" at once.
- [Low] The live region is on merges only; the lock test also files a proposal while another pair is held; "changed after the page was shown" and "gone" have their tests for both tables; browser test of a contributor proposal and of a refused acceptance; the tools' descriptions no longer name the librarian as the only decider.
- Accepted: `proposals.intro` says "a librarian"; an administrator is one, and new copy would need approval.

### Pass 2 — 2026-12-27

No High, no Medium: clean. Two Lows fixed: the badge no longer counts the proposal its page just found outdated; the page's check is tried again after a deadlock (I9).
