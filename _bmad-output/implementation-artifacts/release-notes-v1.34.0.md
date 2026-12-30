**Upgrade impact:** no migration, no new environment variable, no new mount. Back up (*Admin → Backups → Back up now*), then `docker compose pull && docker compose up -d`.

**Behind a reverse proxy?** Check that `MYBIBLI_TRUSTED_PROXIES` lists it. Repeated login failures are now slowed down by client address, and without this setting everyone behind the proxy shares one count.

## New

- **Comfort on a phone** ([#826](https://github.com/guycorbaz/mybibli/issues/826), [#509](https://github.com/guycorbaz/mybibli/issues/509)). Buttons and links are easier to touch, every field shows its border, and Safari no longer zooms when you enter a field. On a very low screen the top bar scrolls away with the page.
- **Repeated login failures are slowed down** ([#830](https://github.com/guycorbaz/mybibli/issues/830)). After three failures, the answer to a wrong password takes 1 to 8 seconds. No account is ever locked, and the right password signs you in at once. This slows down people and simple tools; against a determined attacker, strong passwords and a rate limit at the reverse proxy remain the defence.

## Improvements

- **Amounts, percentages and file sizes** use a decimal comma in German and Italian too, as in French ([#630](https://github.com/guycorbaz/mybibli/issues/630)).
- **Value proposals** ([#630](https://github.com/guycorbaz/mybibli/issues/630)): the page says so when the library's currency has changed since the proposal was filed, and a volume moved to another title meanwhile is no longer taken for deleted.
- **Messages in the page** look and behave the same everywhere, those written by the browser included ([#701](https://github.com/guycorbaz/mybibli/issues/701)).
- **Wish list** ([#734](https://github.com/guycorbaz/mybibli/issues/734)): the message shown for an entry already removed points back to the list.
- **Backups** ([#729](https://github.com/guycorbaz/mybibli/issues/729)): the end of a large backup no longer holds up the rest of the application.
- **Production watching** ([#727](https://github.com/guycorbaz/mybibli/issues/727)): the list of addresses reads better with a screen reader.

## For assistants (`/api/mcp`)

The new protocol library is stricter. An assistant that follows the protocol sees no difference.

- `"arguments": null` is refused (-32602); leaving the field out still works.
- A method of a capability mybibli does not declare answers -32601.
- A malformed JSON body answers 400 instead of 415.
- Duplicate protocol headers are refused.

## Under the hood

- Rust 1.101, sqlx 0.9, rmcp 3.17, argon2 0.6, tower-http 0.7 and others ([#681](https://github.com/guycorbaz/mybibli/issues/681)). Existing passwords and API keys keep working.
- mybibli is built for MariaDB, and nothing changes there. If you run it on MySQL 8 anyway, a password login without TLS (`caching_sha2_password`, `sha256_password`) no longer works.
- Tests and cleanup: [#725](https://github.com/guycorbaz/mybibli/issues/725), [#767](https://github.com/guycorbaz/mybibli/issues/767), [#774](https://github.com/guycorbaz/mybibli/issues/774), [#780](https://github.com/guycorbaz/mybibli/issues/780), [#807](https://github.com/guycorbaz/mybibli/issues/807), [#632](https://github.com/guycorbaz/mybibli/issues/632).

## Documentation

Manual (EN + FR): login failures and trusted proxies in chapter 1, *What's new in 1.34.0* in chapter 8. The PDFs are attached to this release.
