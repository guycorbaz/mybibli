# Story 23.5: Merge two titles — comparison and rules (#591)

Status: done

## Story

As an administrator,
I want to compare two records of the same book before merging,
So that I keep the right one.

Epic 23, decisions D2, D3, D5, D11, D12, D20; every text approved 2026-12-26 (`epics.md`, *23.5 / 23.6 Titles*). No new text.

## Acceptance Criteria

As in `epics.md`, story 23.5, and:

1. Codes are compared in one form: ISBN by the one ISBN rule (an ISBN-10 equals its ISBN-13), ISSN and UPC without separators, a 12-digit UPC as its EAN-13. A blank code is a missing one.
2. A refused pair shows the reason (`merge.refused_code`, `merge.refused_media`), both records without any choice, and not what would move.
3. A field empty on both sides is not shown; an equal one has no choice (D20). The collection and its number are one field. The contributors are compared as people and roles, whatever their order; "Keep both lists" is offered only when it differs from keeping one of them.
4. The series are shown on both sides without a choice: the kept title's places stay, the duplicate's move only in series the kept title is not in (D11).
5. The search lists live titles by name, ISBN or `#number`, never the kept title; each option ends with the title's number, since duplicates share their name.
6. Administrators only: link, page and search. Nothing is written; no button (23.6).

## Dev notes

- `services/title_merge.rs` (rules, comparison), `routes/title_merge.rs`; shared with the contributors' page: `routes/merge_view.rs`, `templates/components/merge_{search,columns,field_row}.html`.
- No lock, no write: no interleavings here. 23.6 lists them and checks the rules again under its locks.

### Local gates — 2026-12-27

Clippy 0. Rust: 2171 unit and 1196 integration tests passed. Browser suite: 566 passed, 2 skipped.

## Senior Developer Review (AI)

### Pass 1 — 2026-12-26

No High, no Medium. Five Lows, all fixed: the detected tome number is shown; a title column missing from the comparison no longer compiles, and a test expects every field; each cover has its own title's name; the labels heading has no colon; the E2E spec waits for the metadata before editing.
