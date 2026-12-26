# Story hotfix-812: the language of a title, read from every source under one code

Status: review

GitHub issues: #812 (P3), #817 (P2), #820. Outside any epic; ships in v1.31.2. One story: the three share `metadata::language` and the same provider files.

## Behaviour

- Every provider stores a two-letter ISO 639-1 code: the 183 ISO 639-1 languages mapped from their ISO 639-2 codes, regional tags reduced (`pt-BR` -> `pt`). An unmapped three-letter code stays as received; codes naming no language (`und`, `mul`, `zxx`, `xx`) give none, so the title takes the default language (#810).
- A record already in the metadata cache is mapped when read.
- OMDb: the first language of `Language` (English names, mapped or left out). MusicBrainz: `text-representation.language` (checked live on 2026-12-26: `eng`).
- TMDb is asked in the instance's default language, read per fetch, and in English at the same time (one more request per film when the default is not English). An empty summary, or a title without a Latin letter, comes from the English answer about the same film id, waited for 500 ms at most once the film is known.

- Stored titles (approved by the project lead on 2026-12-26): `services::language_repair`, once per database, rewrites the listed three-letter codes, Trash included, on titles whose language was never changed by hand. Titles without a recorded source are included (approved the same day: none was recorded before v1.15.0), so a code typed at creation is rewritten too (same language), and a French title may enter "French to check".
- Copy approved the same day: the two "FR or EN" refusals now say "Choose a language from the list." in the four languages (from #818).

## Not done here

- OMDb's `Language` and TMDb's `language` were not checked live (no key on the workstation).
- "French to check" still lists French titles from OMDb and MusicBrainz, the source alone cannot tell old rows from new ones.

## Statement -> proof (manual, chapter 5)

| Statement | Proof |
|---|---|
| TMDb asked in the default language; English summary otherwise | `tmdb.rs::texts_come_in_the_default_language`; E2E `media-type-scanning.spec.ts` (DVD) |
| three-letter codes rewritten once, except where changed by hand | `tests/language_code_repair.rs` |
| OMDb asked first, TMDb for what it does not find | registration order in `main.rs`; `chain.rs` stops at the first answer; a source without a key is skipped |

## Checklist (Rule #25)

(a) no secret written; (b) no clock; (c) no guard; (d) no new control; (e) no new parameter naming a record.

## Review

**Pass 1 (2026-12-26): 0 High, 1 Medium, 8 Low, all fixed.** M1: a slow English request sent after the first used up the chain's time limit and lost the film. Lows: every ISO 639-1 language, unreadable titles, film id compared, E2E per attempt and for TMDb, comment, manual (OMDb first). OMDb's language has unit tests only. `CLAUDE.md` still names `normalize_language`: left to the project lead.

**Pass 2 (2026-12-26): 0 High, 0 Medium, 4 Low.** Fixed: former codes and OMDb names, htmx wait in the E2E, failing English request tested. Accepted: a first TMDb answer in the last half second of the time limit may still be lost.

**Pass 3, stored codes only (2026-12-26): 0 High, 1 Medium, 5 Low.** M1: titles added before v1.15.0 have no recorded source and were skipped; the project lead chose to include them. Fixed: manual wording, the test goes through `prepare_database`. Accepted: regional tags and former two-letter codes already stored stay; an edit form left open across the restart brings the old code back.
