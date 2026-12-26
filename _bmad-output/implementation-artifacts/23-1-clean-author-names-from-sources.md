# Story 23.1: Sources give a clean author name

Status: done

## Story

As a librarian,
I want a scan to credit a person, not a sentence,
So that merged duplicates (#591) do not come back.

Epic 23, decision D8. Files: `src/metadata/{person_name,bnf,provider}.rs`, the mock metadata server, `catalog-bnf-statement.spec.ts`.

## Acceptance Criteria

1. Without a 700, the BnF statement of responsibility (200 $f) gives an author only when its first part (before " ; ") is plainly one name; anything else gives none. Positive shape (Rule #20).
2. A record with a corporate entry (710 / 711) gives no author from its statement, nor does a statement equal to a publisher (210 / 214 $c): "Larousse", "Guides Michelin".
3. A separator left at the end of a name ("Seron,") is removed for every source, in `MetadataResult::normalize_empty_strings`.
4. The statement itself is stored unchanged. Contributors already stored are not rewritten (merging them is 23.4).

## Dev Agent Record

- **Corpus (2026-12-26).** 357 real BnF records (Seron, Dupa, Derib, Lambil, "fondation", Larousse): 299 have a 700, none of its names ends with a separator. Most of the refused cases of the unit test are statements of the others.
- **Where "Seron," comes from: not established.** Not the BnF (above), nor Open Library (291 names read, none). Google Books, the likely one, refused the queries (daily quota). Hence AC3 at the step common to every source.
- A record with a 701 / 702 only keeps giving no structured author: reading 702 by its function code is not in this story.
- The metadata cache keeps an answer for 24 hours and a hit is not cleaned again: a title scanned again the day of the upgrade may still get an old name.
- No visible text changes.

## Senior Developer Review (AI)

### Pass 1 — 2026-12-26

Run by an independent agent, on 1 500 more BnF records (699 with a statement and no 700).

- [High] The two mock ISBNs belonged to `admin-system-settings.spec.ts` (#810) → 9780449000083 and 9780449000090.
- [Medium] Organisations still credited ("Collectif DAEM", "Guides Michelin"): the BnF writes the 710 in another form than the statement → any 710 / 711 refuses the fallback, and so do the words that open a group's or a role's statement.
- [Low] 214 $c read as a publisher; role words without punctuation refused; particles `y`, `ibn` added; the negative E2E case looks more than once; the sentence on the cache corrected.
- Accepted: other plain names refused ("Hans Chr. Andersen", "Ngugi wa Thiong'o", Chinese characters): no author is stored, nothing false.

### Pass 2 — 2026-12-26

2 000 records read again (826 with a statement and no 700): six names credited, five persons and "Michelin". No High, no Medium.

- [Low] Singular forms, "Anonyme" and capitals refused too; two comments and one sentence of this file corrected.
- Accepted: "Michelin", published by "Michelin, éd. des voyages" without a corporate entry: nothing in the record says it is not a person.

### Local gates — 2026-12-26

clippy clean; Rust 2 149 + 1 168 passed; E2E 559 passed, 2 skipped, 0 flaky.
