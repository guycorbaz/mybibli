# Story 23.4: Merge two contributors (#591)

Status: in-progress

## Story

As an administrator,
I want to merge "Seron," into "Pierre Seron",
So that one person has one entry.

Epic 23, decisions D1–D4, D14, D20; every text approved 2026-12-26 (`epics.md`, *23.4 Contributors*).

## Acceptance Criteria

As in `epics.md`, story 23.4, and:

1. A remembered name serves the sources and the agent's accepted credits only (`ContributorService::resolve_source_name_in`): a live contributor of exactly that name wins, then the remembered name, then a new contributor. A name typed by hand never reads it (D14).
2. A remembered name of a contributor in the Trash credits nobody.
3. The contributor page lists the remembered names (Librarian+); an administrator can forget one. Forgetting has no dialog: it changes no record, and the next merge or a hand edit repairs it.
4. Comparison and merge read the versions: what the administrator saw is what is merged, or nothing (409, `merge.changed`).

## Interleavings (Rule #22)

Locks: the two contributors, by primary key, in id order; then the credits of the duplicate by contributor, then the remembered names. A credit writer share-locks the contributor by primary key and inserts its credit in the same transaction (`add_to_title`, the background author credit and the metadata acceptance), so it is wholly before or wholly after a merge.

| Meanwhile | Outcome | Test |
|---|---|---|
| A scan has found the duplicate, its credit not written | The merge waits, then moves the credit | `a_credit_being_written_to_the_duplicate_moves_with_it` |
| A scan's transaction began before the merge, resolves after | The remembered name is read by a locking read: the kept contributor is credited | `a_scan_begun_before_the_merge_credits_the_kept_contributor` |
| A rename or a deletion since the page | Refused, nothing written, no audit row | `a_rename_or_a_deletion_since_the_page_refuses_the_merge` |
| Two opposite merges | One succeeds, the other is refused | `of_two_opposite_merges_one_is_refused` |
| Confirmed twice | The second is refused | `only_an_administrator_sees_and_merges` |
| Work on a third contributor of the same title | No wait | `a_merge_does_not_lock_another_contributor` |
| A deadlock with an acceptance holding a title | Retried on deadlock only, three attempts; nothing half done | the shared rule of `acceptance` |

## Dev notes

- Migration: `contributor_remembered_names` (`name` primary key, the collation of `contributors.name`; cascade with the contributor). Technical rows, no soft delete.
- Credits: moved; one the kept contributor has already in the same role is not doubled (the duplicate's goes to the Trash with it); one the kept contributor had in the Trash is made live again.
- `ContributorModel::update` bumps the version, so a merge sees a rename.
- The contributor's name in the confirmation is the one chosen, not always the kept record's.
