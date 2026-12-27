# mybibli v1.32.0 — a tidy catalogue, in your language

**Upgrade impact:** two automatic migrations, no new environment variable, no new mount; `APP_LANGUAGE` is no longer read. Back up (*Admin → Backups → Back up now*), then `docker compose pull && docker compose up -d`. **Then check your compose file, see below.**

## Security: check your `docker-compose.yml`

The compose file published until now opened the database on port 3306 of the host, with known default passwords. Pulling the new image does not change a file you already have. **If your `db:` service has a `ports:` block, or if you never set your own database passwords**, follow the manual, chapter 8, *Closing the database port of an older compose file*: new passwords in MariaDB and in `.env`, block removed. A tool of yours that connects to port 3306 of the host then stops working.

The new compose file does not publish the database and refuses to start without the two passwords.

Also changed after a full security review of mybibli:

- A new password ends the user's open sessions; an administrator who changes their own keeps the one in use.
- Covers are downloaded from public addresses only, and no longer through an HTTP proxy.
- mybibli does not start if the built-in test accounts cannot be removed.
- No provider key, session token or password hash is written to the log. **Log files written by earlier versions may contain a provider key**: do not share them, delete the old ones, and renew your Google Books, OMDb and TMDb keys if someone else could read them.

## New

- **Merge duplicates** ([#591](https://github.com/guycorbaz/mybibli/issues/591)). An administrator merges a duplicate title or contributor from the page of the one to keep: both records side by side, a choice for each value that differs; volumes, loans, labels and series follow. The name of a merged contributor can be remembered, so the next scan credits the right one. A merge is final: back up first. Two titles whose ISBN, ISSN or UPC differ, or whose media types are incompatible, are never merged.
- **The assistant corrects more** ([#589](https://github.com/guycorbaz/mybibli/issues/589)). It may also propose the media type, genre, language, ISBN and page count, propose to empty a wrong field, to remove a contributor or change their role, and to merge two duplicates. As before, it changes nothing: you decide on each proposal, and only an administrator decides on a merge.
- **Starting data in your language** ([#819](https://github.com/guycorbaz/mybibli/issues/819)). On a new install, the wizard names the genres, conditions, roles and location types in the language you choose. An existing library does not change.

## Fixes

- **Every message in the reader's language** ([#800](https://github.com/guycorbaz/mybibli/issues/800), [#818](https://github.com/guycorbaz/mybibli/issues/818)), refusals and errors included.
- **No error without a word**: the series, contributor and borrower search fields say when your session has expired ([#796](https://github.com/guycorbaz/mybibli/issues/796)), a lost connection is named as such ([#805](https://github.com/guycorbaz/mybibli/issues/805)), and an error is no longer lost when its window was closed ([#802](https://github.com/guycorbaz/mybibli/issues/802)).
- **Author names from the BnF**: a sentence such as "Isaac Asimov ; traduit de l'anglais" is no longer stored as an author. Those already stored stay: merge them into the right contributor; if it does not exist yet, add it to the title first.

## Documentation

Manual (EN + FR): merging, the assistant's new proposals, passwords, and *What's new in 1.32.0* in chapter 8. The PDFs are attached to this release.
