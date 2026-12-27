# Story 23.7: The agent proposes more fields (#589 part 1)

Status: done

## Story

As a librarian,
I want the agent to propose the media type, genre, language, ISBN and page count,
so that I only have to approve.

Acceptance criteria: `epics.md`, story 23.7. Decision: D15 of epic 23.

## Design

- **Filing** (`services/metadata_proposals.rs`): five fields added to `PROPOSABLE_FIELDS`. Media type by its exact code; genre by the exact name of a live genre, stored by id with both names for display; language by any ISO 639 code of `metadata::language`, stored as its two-letter code (an unlisted code is refused); ISBN by the one ISBN rule; page count 1 to 99 999. The refusal lists the media types and the genres.
- **An ISBN held by another live title** is refused at filing, at a line edit and at acceptance (outdated).
- **Acceptance** (`services/metadata_acceptance.rs`): a baseline per field, as before; the genre row is share-locked by primary key until the commit; the new ISBN and media type are carried into the `identity` of the title's other pending items; after the commit, a new ISBN may settle an expected tome, as on the edit form.
- **Hand-edited marks**: language and page count only. No download writes the media type, the genre or the ISBN, and a mark would force the confirmation screen of every later download (#232); the edit form does not mark them either. This narrows the "marked hand-edited" criterion (approved by the project lead on 2026-12-27).
- **Review page**: a genre by its name, a media type by its label, a language by its name in the reader's language (`Intl.DisplayNames` in the browser, code kept: "néerlandais (nl)"; the code alone without JavaScript). Genre and media type are edited from a list.

## Interleavings (Rule #22)

| # | Situation | Expected | Test |
|---|---|---|---|
| I1 | The genre is deleted while the proposal is accepted | The acceptance waits, then the proposal is outdated | `an_acceptance_waits_for_the_delete_of_its_genre` |
| I1b | The genre is deleted once the acceptance has locked it | The delete waits, then answers "in use" | `a_genre_delete_waits_for_the_acceptance` |
| I2 | The genre, the field or the ISBN's holder changed since the filing | Outdated, nothing written | `a_change_since_the_filing_outdates_the_proposal` |
| I3 | Another proposal on the title is pending when an ISBN or a media type is accepted | It stays acceptable | `the_five_fields_are_reviewed_and_written` |
| I4 | Two titles receive the same ISBN at the same instant | Both keep it: no unique key, no lock on an absent row; accepted, as on the edit form | — |

## Copy, approved by the project lead on 2026-12-27 (Rule #25)

| Key | EN | FR | DE | IT |
|---|---|---|---|---|
| `proposals.stale_why_genre_gone` | the genre “%{genre}” no longer exists. | le genre « %{genre} » n’existe plus. | Das Genre „%{genre}“ existiert nicht mehr. | il genere «%{genre}» non esiste più. |
| `proposals.stale_why_isbn_taken` | “%{title}” now has the ISBN %{isbn}. | « %{title} » a maintenant l’ISBN %{isbn}. | „%{title}“ hat jetzt die ISBN %{isbn}. | «%{title}» ha ora l’ISBN %{isbn}. |
| `proposals.edit_error_unknown_genre` | choose a genre from the list | choisissez un genre dans la liste | wählen Sie ein Genre aus der Liste | scegli un genere dall’elenco |
| `proposals.edit_error_language` | a two-letter language code (e.g. fr) | un code de langue à deux lettres (p. ex. fr) | ein Sprachcode aus zwei Buchstaben (z. B. fr) | un codice lingua di due lettere (ad es. fr) |
| `proposals.edit_error_page_count` | a whole number between 1 and %{max} | un nombre entier entre 1 et %{max} | eine ganze Zahl zwischen 1 und %{max} | un numero intero tra 1 e %{max} |

### Local gates — 2026-12-27

Clippy 0. Rust: 2176 unit and 1222 integration tests passed. Browser suite: 568 passed, 2 skipped.

## Senior Developer Review (AI)

### Pass 1 — 2026-12-27

No High, no Medium. Five Low: an unchanged ISBN shared with another title no longer refuses the whole filing; the media type and ISBN changes get the edit form's audit rows; a genre renamed since the filing shows its name of today; a test for the genre deleted second, genre and ISBN in the browser journey. Accepted: a removed language line shows the code alone in the trail (plain text built on the server). German and Italian lines checked.
