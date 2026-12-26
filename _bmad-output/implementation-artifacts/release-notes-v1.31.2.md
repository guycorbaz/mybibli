# mybibli v1.31.2 — setup wizard security, search and languages

**Upgrade impact:** one automatic migration (the list of user languages), no new environment variable, no new mount. Back up (*Admin → Backups → Back up now*), then `docker compose pull && docker compose up -d`.

## Security

**An unfinished setup wizard let anyone who could reach the instance take over the administrator account** ([GHSA-h9qw-987m-qwfq](https://github.com/guycorbaz/mybibli/security/advisories/GHSA-h9qw-987m-qwfq)). All versions up to 1.31.1 are affected when an administrator exists and the wizard was never finished: left after its first step, bypassed with `MYBIBLI_SKIP_SETUP`, or installed before the wizard existed. It now answers the signed-in administrator only.

To check yours, open `/setup` before upgrading: "not found" means the wizard is finished and the instance was not affected. On an exposed instance, also check the user list (*Admin → Users*) and the provider keys after upgrading.

## Fixes

- **Search:** a hyphenated word (Saint-Germain, J.-K. Huysmans) is found as it is written ([#811](https://github.com/guycorbaz/mybibli/issues/811)). A search ending in a lone `%` no longer fails.
- **German and Italian are kept with your account** ([#816](https://github.com/guycorbaz/mybibli/issues/816)). If you use one of them, choose it once more after the upgrade; when the selector already shows it, choose another language first.
- **The wizard pre-selects your language** as the default one, instead of French ([#815](https://github.com/guycorbaz/mybibli/issues/815)).
- **Films and CDs take the language their source gives** (OMDb, MusicBrainz; [#817](https://github.com/guycorbaz/mybibli/issues/817)), and TMDb is asked for titles and summaries in the default language, with the English summary when there is no other ([#820](https://github.com/guycorbaz/mybibli/issues/820)).
- **One code per language** ([#812](https://github.com/guycorbaz/mybibli/issues/812)): every source now gives the two-letter code (`fr`, not `fre`).

## Titles already saved

At its first start this version rewrites the three-letter language codes already stored (`fre` to `fr`, `dut` to `nl`), once, Trash included, except where the language was changed by hand. A few French titles with no recorded source may then appear in the *French to check* filter; leave the right ones as they are.

## Documentation

Manual (EN + FR): *What's new in 1.31.2* in chapter 8. The PDFs are attached to this release.
