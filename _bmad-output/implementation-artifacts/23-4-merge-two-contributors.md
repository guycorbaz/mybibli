# Story 23.4: Merge two contributors (#591)

Status: done

## Story

As an administrator,
I want to merge "Seron," into "Pierre Seron",
So that one person has one entry.

Epic 23, decisions D1–D4, D14, D20; every text approved 2026-12-26 (`epics.md`, *23.4 Contributors*).

## Acceptance Criteria

As in `epics.md`, story 23.4, and:

1. A remembered name serves the sources and the agent's accepted credits only (`ContributorService::resolve_source_name_in`): a live contributor of exactly that name wins, then the remembered name, then a new contributor. A name typed by hand never reads it (D14), one typed by the librarian in a proposal included.
2. A name is remembered as the sources give it since story 23-1, without a trailing separator ("Seron," as "Seron"), and looked up the same way. Nothing is remembered when that is the name that stays. A remembered name of a contributor in the Trash credits nobody.
3. The contributor page lists the remembered names (Librarian+); an administrator can forget one. Forgetting has no dialog: it changes no record, and the next merge or a hand edit repairs it.
4. Comparison and merge read the versions: what the administrator saw is what is merged, or nothing (409, `merge.changed`).

## Interleavings (Rule #22)

Locks: the two contributors, by primary key, in id order; then each credit by primary key (the duplicate's, then the kept contributor's own), then the remembered names. A credit writer share-locks the contributor by primary key and inserts its credit in the same transaction (`add_to_title`, the background author credit and the metadata acceptance), so it is wholly before or wholly after a merge.

| Meanwhile | Outcome | Test |
|---|---|---|
| A scan has found the duplicate, its credit not written | The merge waits, then moves the credit | `a_credit_being_written_to_the_duplicate_moves_with_it` |
| A scan's transaction began before the merge, resolves after | The remembered name is read by a locking read: the kept contributor is credited | `a_scan_begun_before_the_merge_credits_the_kept_contributor` |
| A rename or a deletion since the page | Refused, nothing written, no audit row | `a_rename_or_a_deletion_since_the_page_refuses_the_merge` |
| The kept contributor deleted during the merge | The deletion waits, sees the moved credits and is refused | `a_deletion_during_the_merge_sees_the_moved_credits` |
| The purge deletes a removed credit the merge would make live | The duplicate's credit is moved instead | `a_credit_purged_during_the_merge_is_not_lost` |
| Several adds of credits side by side | No gap lock: the insert goes first; a deadlock left is retried, three attempts | `adds_side_by_side_all_succeed` |
| Two opposite merges | One succeeds, the other is refused | `of_two_opposite_merges_one_is_refused` |
| Confirmed twice | The second is refused | `only_an_administrator_sees_and_merges` |
| Work on a third contributor of the same title | No wait | `a_merge_does_not_lock_another_contributor` |
| A deadlock with an acceptance holding a title | Retried on deadlock only, three attempts; nothing half done | `a_merge_deadlocked_by_an_acceptance_runs_again` |

## Dev notes

- Migration: `contributor_remembered_names` (`name` primary key, the collation of `contributors.name`; cascade with the contributor). Technical rows, no soft delete.
- Credits: moved; one the kept contributor has already in the same role is not doubled (the duplicate's goes to the Trash with it); one the kept contributor had in the Trash is made live again.
- `ContributorModel::update` bumps the version, so a merge sees a rename.
- The contributor's name in the confirmation is the one chosen, not always the kept record's.

### Local gates — 2026-12-27

Clippy 0. Rust: 2168 unit and 1194 integration tests passed. Browser suite: 564 passed, 2 skipped.

## Senior Developer Review (AI)

### Pass 1 — 2026-12-26

No High. Found before it by the new scan test: "Seron," was remembered with its comma, which the sources no longer send (23.1) → remembered in the form they send.

- [Medium] With the duplicate's name chosen, the confirmation and the message named the same person twice → the name that goes, into the name that stays.
- [Medium] A deletion could trash a contributor that a merge had just credited → counted under its lock.
- [Medium] A purge at the same moment could lose a credit → each credit read again under its own lock.
- [Medium] A hand credit, now one transaction, could deadlock (proved by a test, retries were not enough) → the insert goes first, and a deadlock is retried.
- [Medium] Cancel looked effective on a running merge → `data-modal-lock-while-busy`.
- [Low] The audit row names the administrator; a remembered name a live contributor has is not listed; a librarian's name in a proposal is taken as typed; the search button says "Next" (existing text); long names wrap; the refusal in the dialog and the page's accessibility are in the E2E spec.

### Pass 2 — 2026-12-26

No High, no Medium.

- [Low] The agent's "Seron," finds the live "Seron" before a remembered name, and is created without its comma; lock paragraph corrected; the acceptance deadlock has its test.
- Accepted: with a third live contributor already named "Seron", the box offers to remember a name that this contributor keeps for now; it takes effect once that one is merged too.
