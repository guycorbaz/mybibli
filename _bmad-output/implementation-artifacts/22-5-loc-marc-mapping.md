# Story 22.5: Library of Congress MARC mapping (closes #504)

Status: review

## Story

As a librarian cataloguing English-language books,
I want the LoC record's part titles and corporate authors kept, and translators not shown as authors,
So that the title and authors match the book.

Epic 22, decision D9 (confirmed by the project lead 2026-12-23). Files: `src/metadata/library_of_congress.rs`, `src/metadata/marc.rs`, the mock metadata server and `catalog-loc-sru.spec.ts`. Independent of 22-4 (Rule #24).

## Acceptance Criteria

1. **Part title.** 245 $n (part number) and $p (part name) are appended to 245 $a in the order they appear, ISBD punctuation: `". "` before a number and before a name that follows none, `", "` before a name that follows its number — "Star wars. Part 2, The clone wars". Each part is stripped of its trailing ISBD punctuation; $b stays the subtitle.
2. **Authors (D9).**
   - 100 $a (personal main entry), inverted as before;
   - without a 100: 110 / 111 $a (corporate / meeting main entry), kept as written, then each 710 / 711 $a that names an author;
   - each 700 $a that names an author; a 700 with $t (name-title, a related work) is still skipped;
   - an added entry names an author when it carries **no relator**, or an **author relator**: `$4 aut` (code or relator URI ending in `/aut`), or the term `author` (case and trailing `. , ; :` ignored) in $e — in $j for a 711, whose $e is a subordinate unit. Positive shape (Rule #20): any other relator (translator, illustrator, editor, contributor, "author of introduction") drops the entry.
3. **Visible effect (D9, approved with the epic).** A 700 with another relator — e.g. the `contributor.` co-author of the Effective Java record — is no longer an author. The other contributors kept *with their role* are a change request (roles found by id, like genres after #788), not this story.
4. **Tests.** Unit tests with MARCXML fixtures: part title (number + name, name alone, repeated numbers, none), corporate main entry with an author 710 and a publisher 710, meeting main entry with 711 $e (subordinate unit, kept) and 711 $j (host, dropped), corporate entries ignored when a 100 is present, translator `$4 trl`, illustrator `$e illustrator.`, author `$4 aut` (code and URI), `$e author,` among several $e, no relator, editor, name-title `$t` still skipped; the relator positive shape (`auth`, `co-author.`, `author of introduction.` refused). `marc::subfields_in` (ordered subfields) has its own test.
5. **E2E (the chain spec covers LoC).** The mock serves `9780449000052` (on the BnF blocklist) with a part title, a 110, an author 710 and a translator 700; `catalog-loc-sru.spec.ts` scans it and reads "Mapping handbook. Part 2, Coastlines", both corporate names, and no translator.

## Dev Agent Record

- `marc::subfields_in(datafield)` — every non-empty subfield of one datafield, in order (`(code, raw)`), plain or `mxc:`-prefixed closing tags.
- `library_of_congress::{with_part_title, authors_of, is_author_entry}`; `parse_marcxml_record` calls the first two.
- Rule #20: this is provider mapping, not a rewrite of stored data — the part title only appends subfields that are present; the author rule keeps only listed shapes. No production MARC corpus is available locally (the NAS database is out of reach); the fixtures are modelled on real LoC records (Effective Java, the pre-RDA Bomsel record) plus the MARC 21 relator conventions.
- `full_record_maps_the_descriptive_fields` now expects Joshua Bloch alone (Neal Gafter's 700 carries `$e contributor.`).
