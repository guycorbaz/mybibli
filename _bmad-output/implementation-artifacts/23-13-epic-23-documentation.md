# Story 23.13: Documentation (epic 23)

Status: done

## Story

As a reader of the manual,
I want it to match what epic 23 does,
so that I am not misled, above all before a merge, which has no undo.

Acceptance criteria: `epics.md`, story 23.13. Decisions: D1 (a backup is recommended before a merge), D3, D4, D5, D12–D16, D20.

Written on `story/23-11-agent-proposes-merges`. Story 23-10 (its own branch) is documented from its code. Story 23-14 (the compose file and the database passwords) is not: the passages on `docker-compose.yml`, `.env` passwords and the database port are left as they are. Release documents (versions, "What's new", ROADMAP, website) come with the release (Rule #19).

## Acceptance Criteria

1. The manual (EN, FR) describes merging: who, how, what moves, what is refused, remembered names, that it is final, and how to make the backup first.
2. The assistant chapter lists the new proposals; no sentence says that a proposal never empties a value or only adds contributors.
3. The installation chapter describes the starting data; `APP_LANGUAGE` is gone from both manuals.
4. `docs/route-role-matrix.md`, `docs/auth-threat-model.md` and `CLAUDE.md` match the code of the epic.
5. Interface labels are those of `locales/en.yml` / `locales/fr.yml`.
6. Both PDFs are rebuilt, without an unresolved reference.

## Statement → the code that proves it (Rule #26)

| Statement | Proof |
|---|---|
| Merging is for administrators; librarians do not see the link | `routes/{contributor,title}_merge.rs` (`Role::Admin` on every handler); test `only_an_administrator_sees_and_merges` |
| Search from 2 characters, 10 results, the kept record left out | `routes/contributor_merge.rs::merge_search` (`SEARCH_LIMIT`), `models/volume_move.rs::MOVE_CANDIDATE_LIMIT` |
| The kept value is preselected, the duplicate's when the kept one is empty | `components/merge_field_row.html` (`duplicate_preselected`) |
| Credits move, one held twice in a role is not doubled | `services/contributor_merge.rs`; test `credits_move_without_doubling_and_the_name_is_remembered` |
| A remembered name serves sources and the assistant, never a name typed by hand | `ContributorService::resolve_source_name_in` and its two callers (`tasks/metadata_fetch.rs`, `metadata_acceptance.rs`, where a name typed by the librarian takes the other branch) |
| The names are listed for librarians, forgotten by an administrator, without changing a title | `contributor_detail.html`, `contributor_merge::forget_name`, `RememberedNameModel::forget_in` |
| Volumes, loans, series places, labels follow; same series: the kept place stays | `services/title_merge.rs::merge`; tests `everything_of_the_duplicate_follows_the_kept_title`, `a_loan_begun_before_the_merge_follows_its_volume` |
| Different ISBN / ISSN / UPC refused, ISBN-10 = ISBN-13, a missing code accepted; media types refused unless both print | `title_merge::refusal`, `comparable`, `MediaType::is_print` |
| A value chosen between two is protected from downloads | `title_merge.rs` (`by_hand` → `manually_edited_with`) |
| The duplicate's pending proposals become outdated | `services/merge_proposals.rs`; test `an_acceptance_around_the_merge` |
| A record changed since the page: nothing merged | tests `a_changed_or_deleted_record_refuses_the_merge`, `a_rename_or_a_deletion_since_the_page_refuses_the_merge` |
| The Trash does not undo a merge | the volumes, credits, places and labels are moved to the kept record; `services/trash.rs` restores the row only |
| Restoring a backup replaces the whole library | manual, `sec:backups-restore` (story 19-8) |
| Starting names in the language of step 3, once, on a library without title nor location | `services/starting_data.rs::name_in`, `is_new_library`; called by `services/setup.rs` |
| `APP_LANGUAGE` is not read | `grep -rn APP_LANGUAGE src` finds one comment (`i18n/scope.rs`) |
| Twenty tools | `mcp/tools/mod.rs::registry` (11 read, 9 in `PROPOSE_TOOLS`) |
| New proposable fields; the six fields that can be emptied | `metadata_proposals::PROPOSABLE_FIELDS`, `metadata_clearing::CLEARABLE_FIELDS` |
| "will be emptied", "Remove … (…)", "…: … → …"; no Edit on these lines | `proposals.will_clear`, `contributor_remove`, `contributor_role`; module docs of `metadata_clearing.rs`, `credit_corrections.rs` |
| Media type, genre and ISBN carry no hand-edited mark, no download writes them | `metadata_acceptance.rs` (the filter before `manually_edited_with`) |
| Corrections accepted from a proposal keep the others valid | `carry_identity_title`, `carry_identity_codes` |
| A librarian reads a merge proposal and decides nothing | `routes/proposals.rs::require_decider`; test `a_librarian_reads_and_decides_nothing` |
| The record to keep cannot be swapped on the proposal | the form's pair must be the proposal's; test `a_merge_that_does_not_happen_decides_nothing` |
| A merge proposal is outdated by any change of a record; the same pair is blocked in both directions | `proposals::version_counts`; tests `a_record_changed_since_the_filing_outdates_the_proposal`, `a_pair_is_the_same_in_both_directions` |
| Expired session said under the field; "mybibli did not answer"; the late error shown in the page | story 23-10: `static/js/search-session.js`, `feedback-shape.js::genericErrorText`, `mybibli.js::initClosedModalErrors` |

## Commands to run (Rule #26)

No new command. Two blocks the reader copies are touched:

| Command | Where | To check |
|---|---|---|
| the `.env` sample of Method 1 | `01-installation.tex` EN, FR | one line removed (`APP_LANGUAGE`): the E2E stack runs without it |
| `npx @modelcontextprotocol/inspector --cli … --method tools/list` | `13-agents-proposals.tex` EN, FR | command unchanged since story 11-24, which ran it; the expected answer, twenty tools, is asserted over HTTP by `tests/common/mcp.rs::ALL_TOOLS` |

## Sentences corrected

- Assistant chapter: "a proposal … never empties one, and it only adds contributors"; "the fourteen tools" (18 since v1.25.0, now 20); the title correction as the only one that keeps other proposals valid.
- Configuration chapter: a "FR/EN seed (Fiction, Non-fiction, Biography…)" that never existed; roles "Editor, Narrator" that are not seeded.
- Role matrix: "subtitle, description, publisher, publication year, Dewey code and contributors to add"; "complete", while 28 routes of epics 13 to 22 have no row (stated there, not filled in: outside this story).
- `CLAUDE.md`: accepted fields all marked hand-edited; every find-or-create through `ContributorModel` only; the two "known gaps" of 22-9; the literal-name allowlist.

### Local gates — 2026-12-27

Documentation only: the application is the one of story 23.12, whose browser suite passed (581 passed, 2 skipped). Clippy 0. Rust: 2205 unit and 1254 integration tests passed. PDFs rebuilt, no unresolved reference.

## Senior Developer Review (AI)

### Pass 1 — 2026-12-27

- [Medium] The backup made before a merge may be removed by the rotation after 24 hours → said in the warning.
- [Medium, dismissed] "Contributors chosen in a title merge are not protected": they are (`title_merge.rs`, mark `contributors`; test `the_duplicates_values_and_contributors_may_be_chosen`).
- [Low] When a merge proposal is outdated, what a restore brings back, sources after a name typed by hand, a wrong code to correct first, two lines of the role matrix, one line of `CLAUDE.md` → corrected.

### Pass 2 — 2026-12-27

On the assembled release (23-10 and 23-14 included): no High, no Medium. Seven Low, on passwords written in an older compose file, how to reactivate a user, the missing `.env`, French labels → corrected in story 23-14, which edits the same lines; one source path in this file.
