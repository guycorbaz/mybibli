# Story 22.11: Documentation

Status: review

## Story

As a reader of the manual,
I want it to match what v1.31.0 does,
So that I am not misled.

Epic 22, decision D5 (the operator notes of #740) and the epic's documentation. Written on `main` at 22-7: stories 22-8 and 22-9 are not merged, so nothing of them is documented here, and the places 22-8 corrects are left untouched (the label sections of `02-configuration.tex`, the provider table and the BDGest paragraph of `05-metadata-providers.tex`, the BDGest entry of `99-glossary.tex`, `docs/dockerhub-overview.md`). Release documentation (Rule #19: the "What's new in 1.31.0" sections, versions, README, ROADMAP, website) is done at release time, not here.

## Acceptance Criteria

1. **Default genre (22-2).** The reference-data section of the manual (EN, FR) describes the default genre: the "Default" badge, "Make default" and what it changes (no title changes genre), the refused deletion, what happens when no default is recorded, and what an instance that renamed the genre before the upgrade finds.
2. **Series field (22-6, 22-7).** The "Series and tome numbers" section (EN, FR) describes the searchable series field (part of a name, case and accents ignored, from 2 characters, at most 15, a series chosen from the list, the hint when none is chosen) and creating a series from the title page ("Create series “…”", the "New series" window, refusals in the window, then the position and "Add to series").
3. **Restore (22-3, D5).** The restore section carries the two operator notes of #740 — the reverse proxy's 504 while the restore goes on, and the double failure (audit row and journal removal) that the next start would roll back — and the restart message of story 22-3.
4. **Other stories.** The Library of Congress mapping (22-5) is described where a reader would notice it; 22-1 and 22-4 are documented only if visible.
5. **UI labels** are those of `locales/en.yml` / `locales/fr.yml`, word for word.
6. **Rule #26.** Every command the manual asks to copy that this epic touches is run once, as written, on the E2E stack, before the documentation review.
7. **`CLAUDE.md`** Key Patterns: the default genre found by id, the combobox (`autocomplete.js`, `/series/search`), series creation from the title page (ordered `HX-Trigger-After-Swap` events), and what 22-1, 22-3, 22-4, 22-5 changed for a developer. Every name cited exists in the code.
8. **PDFs** are rebuilt once and committed (after 22-8, whose manual corrections come first).

## Tasks / Subtasks

- [x] Manual EN + FR: the default genre (AC 1)
- [x] Manual EN + FR: the series field and series creation from a title (AC 2)
- [x] Manual EN + FR: restore — restart message, the two #740 notes checked against the code (AC 3)
- [x] Manual EN + FR: Library of Congress mapping (AC 4)
- [x] `CLAUDE.md` Key Patterns (AC 7)
- [x] LaTeX build check (both languages compile; PDFs not committed)
- [x] Rule #26 runs on the E2E stack (AC 6) — done 2026-12-24, see the list below
- [ ] PDFs rebuilt and committed (AC 8) — **pending** (once, after 22-8)
- [ ] Documentation review (Rule #6), German / Italian not concerned (no locale change)

## Dev Notes

- **The two #740 notes were already in the manual** (story 19-11, commit `227b07cf`): "Behind a reverse proxy" and the last item of "After the restore". Both were checked against the code after 22-3 and still hold: a restore whose `restored` audit row *and* journal removal both fail, without a panic, answers "restored" and is rolled back by the next boot (`recover_at_boot`, `journal_already_settled`); the restore POST still waits for the end of the restore. This story adds what 22-3 changed around them.
- **Restart message (22-3).** New subsection: the text of `error.restore.restart_needed`, no "Log in again" link, maintenance until the restart, the command, and "do not restore the safety backup". The reverse-proxy note says to follow the Maintenance page's text when it stays (the window that would have shown the outcome was cut by the proxy). Step 1 of "Restoring by hand" no longer says a missing journal always means a finished restore: since 22-3 a finished restore shows the restart message, and the "by hand" message with no journal is a rollback that worked followed by a panic (D-22-3-1) — the instruction (restart, restore nothing by hand) is unchanged.
- **"Since 1.31.0"** is written in the body text, as story 21-11 wrote "Since 1.30.0": the epic names v1.31.0 as its release. No version line, "What's new" section or "Current version" was touched.
- **22-1** (search lookups fail loudly) has nothing a reader would look up: a database error during an exact hit shows the usual error instead of a half-empty row. **22-4** lifts a wrong refusal (accented contributor names of 128–255 characters); the manual never stated a byte limit. Neither is in the manual; both are in `CLAUDE.md`.
- **22-5.** A new subsection in the providers chapter (outside the provider table and the BDGest paragraph): part titles kept, only authors are authors, corporate / meeting main entries, first author credited, existing titles unchanged. The sentence "The genre `Non classé` is the default…" of the same chapter's troubleshooting list now points to the default-genre section (the name is no longer fixed).
- **Left out because not verified in the code:** whether "Re-download metadata" on an existing title replaces its credited author (so the manual does not promise that a re-download applies the new Library of Congress mapping); whether a manually created title can be saved without a genre (the manual says "a title that arrives without a genre — a scan, typically").

### Rule #26 — commands run on the E2E stack (2026-12-24)

Not run by the author of this story (the E2E stack was in use). To run once, exactly as written:

| Command | Where | Status |
|---|---|---|
| `docker compose restart mybibli` | `docs/manual/en/07-backup-restore.tex:325`, `docs/manual/fr/07-backup-restore.tex:372` (new, "If mybibli asks for a restart") | run as written (`COMPOSE_FILE` pointing at the E2E compose file, whose service is `mybibli`): container restarted, `/health` 200 |
| `sudo rm backups/.restore-in-progress.json` | `docs/manual/en/07-backup-restore.tex:370`, `docs/manual/fr/07-backup-restore.tex:425` (unchanged, the #740 double-failure note) | run in the E2E container from `/app` on a journal file created for the run, without `sudo` (the container runs as root; its backup folder is not on the host): file removed |
| `docker compose restart mybibli` (inline) | `docs/manual/en/07-backup-restore.tex:437`, `docs/manual/fr/07-backup-restore.tex:500` (command unchanged, the sentence around it reworded) | same command as the first row: run |

The manual's commands assume the reader's install (`docker-compose.yml` in the current folder, service `mybibli`, `backups/` mounted beside it); on the E2E stack the compose file is `tests/e2e/docker-compose.test.yml`.

## Dev Agent Record

### Agent Model Used

Claude Fable 5.2 (claude-fable-5-2)

### Completion Notes List

- `docs/manual/{en,fr}/02-configuration.tex`: new subsection "The default genre" / « Le genre par défaut » (`sec:default-genre`) in "Reference data"; the Delete item of "CRUD semantics" points to it.
- `docs/manual/{en,fr}/03-usage.tex`: "Series and tome numbers" opens with two new subsections, "Finding the series" / « Trouver la série » (`sec:series-field`) and "Creating a series from the title page" / « Créer une série depuis la page du titre » (`sec:series-create-from-title`); the sentence about the selector listing every series is gone.
- `docs/manual/{en,fr}/07-backup-restore.tex`: new subsection "If mybibli asks for a restart" / « Si mybibli demande un redémarrage » (`sec:restore-restart-needed`); one sentence added to "Behind a reverse proxy"; step 1 of "Restoring by hand" reworded.
- `docs/manual/{en,fr}/05-metadata-providers.tex`: new subsection "Titles and authors from the Library of Congress" / « Titres et auteurs venant de la Library of Congress » (`sec:loc-mapping`); the default-genre sentence of the troubleshooting list.
- `CLAUDE.md`: six Key Patterns entries (default genre, combobox, series created from the title page, search lookups, contributor writes, Library of Congress mapping); the restore paragraph gains the panic outcomes of 22-3; Source Layout names `title_series_create.rs` and `admin_genre_default.rs`; the E2E own-project list names `admin-default-genre`. Every identifier cited was checked with grep.
- Build: `cd docs/manual && ./build.sh` — both PDFs built without error; no undefined reference; PDFs restored (`git checkout`) and the build cleaned. Not committed.
- No code, no locale, no test changed: no cargo or Playwright gate applies.

### File List

- `docs/manual/en/02-configuration.tex`, `docs/manual/fr/02-configuration.tex`
- `docs/manual/en/03-usage.tex`, `docs/manual/fr/03-usage.tex`
- `docs/manual/en/05-metadata-providers.tex`, `docs/manual/fr/05-metadata-providers.tex`
- `docs/manual/en/07-backup-restore.tex`, `docs/manual/fr/07-backup-restore.tex`
- `CLAUDE.md`
- `_bmad-output/implementation-artifacts/22-11-documentation.md` — new
- `_bmad-output/implementation-artifacts/sprint-status.yaml` — the `22-11` line

## Senior Developer Review (AI)

### Pass 1 — 2026-12-24 (fact check against the code)

Fixed:
- [Medium] "After an upgrade": "the default is not the genre you renamed" was false when the renamed genre bears the instance's default name (`DefaultGenreService::recover` adopts a genre already so named) → "may not be", and the reader is told to look at which row carries the badge (EN/FR).
- [Low] "If the default genre is missing" omitted the adoption (a live namesake taken, a trashed one restored) → said (EN/FR).
- [Low] Library of Congress: an organisation is never an author when the book has a personal author → said (EN/FR).
- [Low] One-character sentence: one creates a series, not a name; FR pronoun fixed.
- [Low] Stale module doc of `library_of_congress.rs` (authors row) → matches `authors_of`.

Accepted (Low): `\ref{sec:default-genre}` prints the enclosing section's number (unnumbered subsection, as `sec:health-watch`); "Titles already in the catalogue are not changed" stays without a re-download clause (the re-download does not rewrite the credited author).

### Pass 2 — 2026-12-24

No Medium or High finding. Fixed (Low): "restored from the Trash" → "a deleted genre of that name is reactivated" (genres are not in the Trash tab), EN/FR. Accepted (Low): "personal author" means the record's main entry (a record with no 100, an author-relator 710 and a personal 700 credits the organisation — rare shape); the module doc's authors row stays a summary (`authors_of` and CLAUDE.md carry the detail).
