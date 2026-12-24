# mybibli v1.31.0 — first-priority bugs, and two requests from another library

The closing release of epic 22. After v1.30.0 the tracker held four first-priority (`priority:P1`) issues, and on 2026-12-22 an outside user, @KoenR3, filed a bug and a change request — the first issues mybibli received from another library. This release fixes the four P1s first, then both of his, then drains review findings: 10 issues closed by the epic, plus [#784](https://github.com/guycorbaz/mybibli/issues/784) fixed just after v1.30.0.

**Upgrade impact: two migrations, run at the first start.** One records the default genre in the settings; the other makes series names compare without case or accents. No new environment variable, no new mount. Back up (*Admin → Backups → Back up now*), then `docker compose pull && docker compose up -d`. If you had renamed the genre "Non classé", read *For operators* below.

## What's new

**The default genre can be renamed** ([#788](https://github.com/guycorbaz/mybibli/issues/788), reported by @KoenR3). mybibli looked up the genre it gives to titles created without one by its French name, "Non classé": once an admin had renamed it, the next scan created a second "Non classé", and the *Uncategorized* filter missed the titles of the renamed one. The default genre is now recorded by its id. Rename it into your library's language like any other genre: scans keep filing into it. In *Admin → Reference data → Genres* its row carries a **Default** badge, and every other genre has a **Make default** button — the badge moves, no title changes genre. Deleting the default genre is refused, even when it is empty: make another genre the default first. If no default is recorded (or the recorded genre no longer exists), mybibli takes — or creates — the genre named "Uncategorized" in the instance's default language and records it.

**A searchable series field on the title page** ([#789](https://github.com/guycorbaz/mybibli/issues/789), requested by @KoenR3). The **Series** field of a title page was a dropdown of every series. It is now a search field: type part of a name and, from the second character, mybibli lists up to 15 series whose name contains it — those starting with it first, case and accents ignored ("asterix" finds "Astérix"). Choose with the mouse, or with the arrow keys and Enter; a line under the field says how many series were found. A series must be chosen from the list: otherwise *Add to series* answers *Choose a series from the list.* under the field. The contributor field uses the same combobox.

**Create a series without leaving the title** ([#789](https://github.com/guycorbaz/mybibli/issues/789)). When no series bears the name you typed, the last line of the list reads *Create series “…”*. It opens a **New series** window with the fields of the series form (name pre-filled, description, type, total for a closed series); refusals show under their field in the window. Once the series is created the window closes, the field holds the new series and the cursor is in **Position**: enter it and choose *Add to series*. The field is there even in a library without any series.

**Library of Congress records read more closely** ([#504](https://github.com/guycorbaz/mybibli/issues/504)). The number and the name of a part follow the title, punctuated as catalogues do — "Star wars. Part 2, The clone wars" (they were dropped). Only authors are authors: a person the record marks as translator, illustrator, editor or any role other than author is no longer taken for an author — a translator could end up credited as the author of a book. A book without a personal author gets its corporate or conference author, with its subdivisions ("United States. Congress. House"); an organisation merely listed beside the book is an author only when the record says so. mybibli still credits the first author of a record. Titles already in the catalogue are not changed.

## Fixes

- **A search never shows half a result** ([#517](https://github.com/guycorbaz/mybibli/issues/517)). When the database fails while mybibli completes an exact hit — an ISBN, a V-code, a title number `#<id>` — the search answers its usual error, on the home page, in API v1 and in the MCP tools `search_titles` and `list_titles_without_cover`, instead of a row with no genre, no author or `volume_count: 0`. Missing data is still not an error.
- **A restore that worked never asks to be undone** ([#740](https://github.com/guycorbaz/mybibli/issues/740)). If mybibli fails right after a successful restore, while reloading its settings, the window and then every page read *The backup was restored, but mybibli could not finish reloading its settings. Do not restore the safety backup: restart mybibli, then log in again.* — earlier versions sent the reader to the safety backup. A restore that stops before changing anything removes its own journal, so the next start has nothing to roll back. The restore request itself is now admitted like any other request, and refused with the maintenance answer while a restore runs.
- **Contributors under simultaneous use** ([#722](https://github.com/guycorbaz/mybibli/issues/722)). A credit can no longer attach a title to a contributor that was deleted or renamed at the same moment; restoring a row from the Trash locks that row only; the background author lookup retries once on a deadlock; accepting a metadata proposal whose credit was added by hand meanwhile lists it as already present instead of failing. A contributor name may hold 255 characters, accented or not — the limit was counted in bytes, so a long accented name was refused.
- **Errors in a confirmation window** ([#710](https://github.com/guycorbaz/mybibli/issues/710)). When the answer to a window's Confirm is not a mybibli message — a reverse proxy's error page, plain text, an empty answer — the window shows *Server error (N) — please try again.* instead of that page. A network error, a timeout or an aborted request keeps the window open instead of closing it as if the action had succeeded.
- **Texts in the reader's language** ([#773](https://github.com/guycorbaz/mybibli/issues/773), [#710](https://github.com/guycorbaz/mybibli/issues/710)). A cover is described as "Cover of …" in the reader's language on every page that shows one; the progress dots of the first-launch wizard are named in the wizard's language; the refusals of location creation and edit, and the “added” / “removed” contributor messages of the catalog page, follow the request's language (what remains is [#800](https://github.com/guycorbaz/mybibli/issues/800)).
- **Location messages that say what to do** ([#781](https://github.com/guycorbaz/mybibli/issues/781)). A parent chosen inside the location itself: *This parent cannot be chosen: it is inside this location. Choose a parent outside it.* An organisational location that still holds volumes: the message counts them, with its own wording for one volume. A scanned L-code no location bears: *No location has the label …. Check the label, or create the location under Locations first.*
- **The documented install works without the source tree** ([#784](https://github.com/guycorbaz/mybibli/issues/784)). The shipped `docker-compose.yml` runs the published image (`gcorbaz/mybibli:latest`) instead of building from source; `docker-compose.dev.yml` still builds.
- **The manual tells only the truth** ([#785](https://github.com/guycorbaz/mybibli/issues/785)). The manual and the Docker Hub overview no longer describe label printing (mybibli reads labels, you print them with any Code-128 software) or BDGest lookups (listed, never finds a title), and say that K10plus, one of the eight sources mybibli queries, only completes records.

## Maintenance

- **Security update: `serde_json` 1.0.157** (was 1.0.154), and `serde` 1.0.230 in place of 1.0.229, which its authors withdrew. Three advisories published on 2026-12-06 (RUSTSEC-2026-0649, -0650, -0659); the most serious: parsing a JSON value from untrusted input can overflow the stack. mybibli reads JSON sent by agents and by metadata providers.
- **Bug priorities** P1–P4 on every bug-like issue, and Foundation Rule #27: an open P1 is fixed before any new feature.
- **One combobox** (`static/js/autocomplete.js`, declarative) for the series and contributor fields; `contributor.js` is gone. New endpoint `GET /series/search?q=` (Librarian+).
- **Audits.** The templates audit refuses a literal word next to an interpolation in a template's `alt`, `aria-label`, `title` or `placeholder`.
- **Lock-scope tests** for the Trash restore and the live-name insert of contributors (Rule #22); debug-only panic points test the restore's edge cases.
- No English text left in the JavaScript of the generic error line: it comes from the page's locale bundle.
- An epic smoke test from a blank browser.

## For operators

- **If you renamed "Non classé" before upgrading.** The migration records as default the genre named exactly "Non classé". If you had renamed it, that is the "Non classé" a scan re-created under the earlier versions, if there is one; otherwise mybibli takes or creates the genre named "Uncategorized" in the instance's default language the next time it needs one. Open *Admin → Reference data → Genres* once, look at which row carries the **Default** badge and, if it is not the one you want, click **Make default** on the right one; then move the titles of the other genre from their edit form and delete it once it is empty. An instance that never renamed the genre has nothing to do.
- **If a restore ends with "restart mybibli".** Do just that — `docker compose restart mybibli` — then log in with an account of the restored library. Do not restore the safety backup: the library already is the restored one.
- **Backups.** A backup written by 1.31.0 holds the two new migrations; like any backup, it is refused by an older mybibli. A backup from an earlier version restores on 1.31.0 as before.
- **Library of Congress.** The new reading applies to lookups made from now on; nothing rewrites the titles you have.

## Documentation

Manual (EN + FR): chapter 2 — the default genre (badge, *Make default*, the refused deletion, after an upgrade), labels are read and not printed; chapter 3 — finding the series, creating a series from the title page; chapter 5 — titles and authors from the Library of Congress, the eight sources and BDGest; chapter 7 — "If mybibli asks for a restart"; chapter 8 carries "What's new in 1.31.0"; the install commands point at v1.31.0, whose compose file runs the published image. The manual PDFs (EN + FR) are attached to this release.

## Merged pull requests since v1.30.0

- [#782](https://github.com/guycorbaz/mybibli/pull/782) Epic 21 retrospective
- [#783](https://github.com/guycorbaz/mybibli/pull/783) Chore: bug priorities P1–P4, Rule #27, a simpler roadmap page, current test counts
- [#786](https://github.com/guycorbaz/mybibli/pull/786) Chore: a README for visitors, fact-checked website copy, and a compose file that runs the published image (closes #784)
- [#790](https://github.com/guycorbaz/mybibli/pull/790) Epic 22: planning — P1 first, then #788 / #789 (v1.31.0)
- [#791](https://github.com/guycorbaz/mybibli/pull/791) Story 22-1: search lookups fail loudly (closes #517)
- [#792](https://github.com/guycorbaz/mybibli/pull/792) Story 22-2: the default genre is found by its id (closes #788)
- [#793](https://github.com/guycorbaz/mybibli/pull/793) Story 22-3: restore edge cases (closes #740)
- [#794](https://github.com/guycorbaz/mybibli/pull/794) Story 22-4: contributor races, the remaining items (closes #722)
- [#795](https://github.com/guycorbaz/mybibli/pull/795) Story 22-5: Library of Congress MARC mapping (closes #504)
- [#797](https://github.com/guycorbaz/mybibli/pull/797) Story 22-6: a searchable series field on the title page (#789 part 1)
- [#798](https://github.com/guycorbaz/mybibli/pull/798) Story 22-7: create a series from the title page (closes #789)
- [#799](https://github.com/guycorbaz/mybibli/pull/799) Story 22-8: cover alt text in the reader's language, and the manual tells only the truth (closes #773, #785)
- [#801](https://github.com/guycorbaz/mybibli/pull/801) Story 22-10: epic 22 smoke test
- [#803](https://github.com/guycorbaz/mybibli/pull/803) Story 22-9: drain the Lows — modals and locations (closes #710, #781)
- [#804](https://github.com/guycorbaz/mybibli/pull/804) Story 22-11: epic 22 documentation

## Closed issues

- From another library — thank you, @KoenR3: [#788](https://github.com/guycorbaz/mybibli/issues/788) the default genre found by its French name (bug, P1), [#789](https://github.com/guycorbaz/mybibli/issues/789) a searchable series field and creating a series from the title page (change request).
- First priority (P1): [#517](https://github.com/guycorbaz/mybibli/issues/517) search lookups hiding errors behind defaults, [#740](https://github.com/guycorbaz/mybibli/issues/740) restore edge cases, [#722](https://github.com/guycorbaz/mybibli/issues/722) contributor races, [#504](https://github.com/guycorbaz/mybibli/issues/504) Library of Congress MARC mapping.
- Bugs: [#784](https://github.com/guycorbaz/mybibli/issues/784) the documented install built from source, [#773](https://github.com/guycorbaz/mybibli/issues/773) cover alt text hard-coded in English, [#785](https://github.com/guycorbaz/mybibli/issues/785) the manual and the Docker Hub page describing features that do not exist.
- Review findings: [#710](https://github.com/guycorbaz/mybibli/issues/710) modal errors and request locale, [#781](https://github.com/guycorbaz/mybibli/issues/781) location error copy.
- Follow-ups opened during the epic: [#796](https://github.com/guycorbaz/mybibli/issues/796) (search-as-you-type fields fail silently when the session has expired), [#800](https://github.com/guycorbaz/mybibli/issues/800) (messages still in the instance language or in English), [#802](https://github.com/guycorbaz/mybibli/issues/802) (an error answering a Confirm is lost when the modal was closed before the answer); from the retrospective: [#805](https://github.com/guycorbaz/mybibli/issues/805) (a real “connection lost” text), [#806](https://github.com/guycorbaz/mybibli/issues/806) (Library of Congress contributors kept with their role), [#807](https://github.com/guycorbaz/mybibli/issues/807) (a registry of E2E spec ids).

**Full changelog:** https://github.com/guycorbaz/mybibli/compare/v1.30.0...v1.31.0
