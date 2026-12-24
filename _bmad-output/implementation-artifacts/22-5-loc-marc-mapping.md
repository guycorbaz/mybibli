# Story 22.5: Library of Congress MARC mapping (closes #504)

Status: done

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
5. **E2E (the chain spec covers LoC).** The mock serves `9780449000052` (on the BnF blocklist) with a part title, no main entry, a translator 700, a sponsor 710 without relator and an author 710; `catalog-loc-sru.spec.ts` scans it and reads "Mapping handbook. Part 2, Coastlines" and the author 710 as the credited contributor, neither the translator (the credited author before #504) nor the sponsor. mybibli stores the first author only (`tasks/metadata_fetch.rs`), so the order of the author list decides what the page shows; the 110 / 111 cases are unit-tested.

## Dev Agent Record

- `marc::subfields_in(datafield)` — every non-empty subfield of one datafield, in order (`(code, raw)`), plain or `mxc:`-prefixed closing tags.
- `library_of_congress::{with_part_title, authors_of, is_author_entry}`; `parse_marcxml_record` calls the first two.
- Rule #20: this is provider mapping, not a rewrite of stored data — the part title only appends subfields that are present; the author rule keeps only listed shapes. No production MARC corpus is available locally (the NAS database is out of reach); the fixtures are modelled on real LoC records (Effective Java, the pre-RDA Bomsel record) plus the MARC 21 relator conventions.
- `full_record_maps_the_descriptive_fields` now expects Joshua Bloch alone (Neal Gafter's 700 carries `$e contributor.`).

## Decisions for the project lead (Rule #25) — approved

The review found that D9's wording ("110/111 $a …, then 710/711 $a") would show sponsors and truncated government names as authors. Implemented in the cautious direction, pending approval:

- **D-22-5-1 — an added corporate entry (710 / 711) is an author only with an explicit author relator** (`$4 aut`, `$e author`; `$j` for a 711). Without a relator it is mostly a sponsor, an issuing body or a platform (AACR2 records rarely mark them), so it is dropped. The 110 / 111 main entry stays an author without a relator. A 700 without a relator stays an author (as before, D9).
- **D-22-5-2 — a corporate or meeting name keeps its subordinate units**: $a, then each $b (body) / $e (meeting), joined by ". " — "United States. Congress. House", not "United States".

## Senior Developer Review (AI)

### Pass 1 — 2026-12-23 (Blind Hunter, Edge Case Hunter, Acceptance Auditor)

No High. DE / IT: no locale change.

Fixed:
- [Medium] 710 / 711 without relator read as authors → D-22-5-1 (explicit author relator required).
- [Medium] Corporate names cut to $a → D-22-5-2 (subordinate units kept).
- [Medium] AACR2 relators `joint author`, `jt. author` now count as author.
- [Medium] Doubled punctuation before a part ("What now?. Part 2", "Inc.. Papers"): no period added after `?`, `!` or a kept period.
- [Medium / Low] A self-closing `<subfield code="b"/>` swallowed the next subfield: skipped.
- [Low] An empty 100 no longer hides the 110 / 111 fallback.
- [Low] Order: 110/111, then author 710/711, then 700s (D9's order).
- E2E record gets an unmarked 710 (sponsor), asserted absent.

Accepted:
- Translators, illustrators, editors dropped rather than kept with their role — D9 (change request for roles by id).
- The `contributor.` 700 of the Effective Java record (Neal Gafter) is no longer an author — D9's positive shape; a record marking a co-author "contributor" is a miss, not a false author.
- $n / $p appended to the title even when $b precedes them — the title / subtitle split follows the fields, not their position.
- Other namespace prefixes / single-quoted attributes — limits of the shared reader, older than this story (LoC SRU emits neither).
- `subfields_in` beside `first_subfield_in` — rewriting the shared reader on it is out of this story's scope.
- Rule #20 corpus: provider mapping, not a rewrite of stored data; positive shapes only.

### Pass 2 — 2026-12-23 (Blind Hunter, Edge Case Hunter)

No High. The one Medium of the blind layer — raw values not decoded in the part title and subordinate units — does not hold: both go through `descriptive` → `decoded` → `decode_xml_text`. The others repeat pass-1 decisions (D9 `contributor.`, no relator on a 700, meeting qualifiers, reader limits).

Fixed (Low): a relator URI with a trailing `/` or `.html`; several terms in one `$e` ("author, illustrator", "author and illustrator"); a 700 with `$j` (attribution qualifier, "Attributed to") is not an author; an unspaced colon before a part ("Title:. Part 2"); the doc comment on corporate names.

Accepted (Low): a closing quote before a part; a literal `code="` inside a subfield's text (shared reader limit); exact duplicate check; author order (D9's order: main entry, author 710/711, 700s).

The story is clean (Rule #6); D-22-5-1 and D-22-5-2 approved by the project lead on 2026-12-24.
