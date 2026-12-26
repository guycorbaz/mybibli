# Story hotfix-810: a new title takes its source's language, else the default one

Status: review

GitHub issue: #810 (closes), reported by a user, P1. Outside any epic; ships in patch v1.31.1 (decided 2026-12-26).

## Story

As a librarian whose library is not French, I want new titles to carry their own language, or my default language when it is unknown, so that the catalogue does not say French for books that are not.

## Decisions (approved by the project lead, 2026-12-26)

- **D1** Language unknown: the instance default language. The field stays required.
- **D2** Titles already stored: a list to correct by hand; nothing is rewritten.
- **D3** The list is a filter chip on the home page, Librarian+: "French to check" / "Français à vérifier" / "Französisch prüfen" / "Francese da verificare".
- **D4** Criterion: language `fr`, never set by hand, source that gave no language (Open Library, Comic Vine, OMDb, MusicBrainz, BDGest, none), ISBN outside 978-2 / 979-10. A confirmed French title stays listed (told to the lead).
- **D5** The help of the "Default language" setting also names new titles (wording announced to the lead, no objection so far).

## Acceptance Criteria

1. Both scan paths, and a blank language in the manual and edit forms, give the default language, read on each use.
2. The new title form is pre-filled with it.
3. Open Library's `languages` is read (first entry), as a 2-letter code when known.
4. The filter lists exactly the titles of D4; anonymous visitors do not get it.

## Statement -> proof (manual, chapter 5)

| Statement | Proof |
|---|---|
| source, else default language | `TitleService::default_language`; `metadata_fetch` `COALESCE(?, language)`; E2E #810 |
| form filled in with it | `title_form.html`, E2E #810 |
| list criterion | `FRENCH_TO_CHECK_SQL`; `french_to_check_lists_only_unconfirmed_french` |
| a corrected title leaves the list | E2E #810 |

## Checklist (Rule #25)

No secret; no clock; (c) size on the real library unknown, the list is paginated and changes nothing; (d) the chip reuses the shared names; (e) Librarian+ only.

## Not in scope

BnF stores `fre` where others store `fr`: separate issue.

## Senior Developer Review (AI)

**Pass 1 (2026-12-26): 0 High, 1 Medium, 7 Low.** Fixed: M1 (the E2E test searched a hyphenated name the search cannot find), L1 (manual: recorded source, new titles included), L2 (both blank forms tested over HTTP), L3 (role gate tested on the result list), L5 (config comment, route matrix), L7. L4 (setup wizard label "Default UI language") is visible copy: left to the project lead. L6 (three-letter codes such as `dut`) joins the BnF `fre` issue.

**Pass 2 (2026-12-26): 0 High, 1 Medium, 1 Low.** The Medium, brought in by the M1 fix, was in the E2E spec (`row` matched the hidden card link on a full page): it targets the table. L8 (line widths in the manual sources) accepted: no effect on the PDF.
