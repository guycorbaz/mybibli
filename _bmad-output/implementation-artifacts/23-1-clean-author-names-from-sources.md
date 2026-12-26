# Story 23.1: Sources give a clean author name

Status: review

## Story

As a librarian,
I want a scan to credit a person, not a sentence,
So that merged duplicates (#591) do not come back.

Epic 23, decision D8. Files: `src/metadata/{person_name,bnf,provider}.rs`, the mock metadata server, `catalog-bnf-statement.spec.ts`.

## Acceptance Criteria

1. Without a 700, the BnF statement of responsibility (200 $f) gives an author only when its first part (before " ; ") is plainly one name; anything else gives none. Positive shape (Rule #20).
2. A name equal to the record's publisher (210 $c) or to a corporate entry (71x $a) is not an author ("Larousse").
3. A separator left at the end of a name ("Seron,") is removed for every source, in `MetadataResult::normalize_empty_strings`.
4. The statement itself is stored unchanged. Contributors already stored are not rewritten (merging them is 23.4).

## Dev Agent Record

- **Corpus (2026-12-26).** 357 real BnF records (Seron, Dupa, Derib, Lambil, "fondation", Larousse): 299 have a 700, none of its names ends with a separator. The statements of the others are the refused cases of the unit test.
- **Where "Seron," comes from: not established.** Not the BnF (above), nor Open Library (291 names read, none). Google Books, the likely one, refused the queries (daily quota). Hence AC3 at the step common to every source.
- A record with a 701 / 702 only keeps giving no structured author: reading 702 by its function code is not in this story.
- The metadata cache holds raw answers for 24 hours: a title scanned again the day of the upgrade may still get an old name.
- No visible text changes.
