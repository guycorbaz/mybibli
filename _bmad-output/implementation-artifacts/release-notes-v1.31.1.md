# mybibli v1.31.1 — the language of new titles

A patch on v1.31.0 for a first-priority bug reported by @aplaceforallmystuff ([#810](https://github.com/guycorbaz/mybibli/issues/810)).

**Upgrade impact: none.** No migration, no new environment variable, no new mount. Back up (*Admin → Backups → Back up now*), then `docker compose pull && docker compose up -d`.

## Fixes

- **New titles are no longer saved as French by default.** `fr` was written whenever the metadata source, or the form, gave no language. The *Default language* set in *Admin → System* is used instead, for scans and for forms left blank, and the new title form is filled in with it. A change of the setting applies to the next title.
- **Open Library's language is read.** Its record often names the language; mybibli ignored it. When the record names none, the default language is used.

## Titles already saved

A wrong `fr` cannot be told apart from a right one, so nothing is rewritten. The new **French to check** filter on the home page (Librarian and above) lists the titles in French whose language was never changed by hand, whose recorded source is Open Library, Comic Vine, OMDb, MusicBrainz or BDGest (or none is recorded), and whose ISBN is not from the French-language area (978-2, 979-10). Open a title, press *Edit metadata*, correct its language: it leaves the list. Real French titles can appear there; leave them as they are, they stay listed.

## Documentation

Manual (EN + FR): *The language of a title* in chapter 5, *What's new in 1.31.1* in chapter 8. The PDFs are attached to this release.
