# Story hotfix-812: the language of a title, read from every source under one code

Status: review

GitHub issues: #812 (P3), #817 (P2), #820. Outside any epic; ships in v1.31.2. One story: the three share `metadata::language` and the same provider files.

## Behaviour

- Every provider stores a two-letter ISO 639-1 code: the 183 ISO 639-1 languages mapped from their ISO 639-2 codes, regional tags reduced (`pt-BR` -> `pt`). An unmapped three-letter code stays as received; codes naming no language (`und`, `mul`, `zxx`, `xx`) give none, so the title takes the default language (#810).
- A record already in the metadata cache is mapped when read.
- OMDb: the first language of `Language` (English names, mapped or left out). MusicBrainz: `text-representation.language` (checked live on 2026-12-26: `eng`).
- TMDb is asked in the instance's default language, read per fetch, and in English at the same time (one more request per film when the default is not English). An empty summary, or a title without a Latin letter, comes from the English answer about the same film id, waited for 500 ms at most once the film is known.

## Not done here

- Titles already stored keep their code (`fre`, `dut`): the repair of stored data is the project lead's decision (#812).
- OMDb's `Language` and TMDb's `language` were not checked live (no key on the workstation).
- "French to check" still lists French titles from OMDb and MusicBrainz, the source alone cannot tell old rows from new ones.

## Statement -> proof (manual, chapter 5)

| Statement | Proof |
|---|---|
| TMDb asked in the default language; English summary otherwise | `tmdb.rs::texts_come_in_the_default_language`; E2E `media-type-scanning.spec.ts` (DVD) |
| OMDb asked first, TMDb for what it does not find | registration order in `main.rs`; `chain.rs` stops at the first answer; a source without a key is skipped |

## Checklist (Rule #25)

(a) no secret written; (b) no clock; (c) no guard; (d) no new control; (e) no new parameter naming a record.

## Review

**Pass 1 (2026-12-26): 0 High, 1 Medium, 8 Low, all fixed.** M1: a slow English request sent after the first used up the chain's time limit and lost the film. Lows: every ISO 639-1 language, unreadable titles, film id compared, E2E per attempt and for TMDb, comment, manual (OMDb first). OMDb's language has unit tests only. `CLAUDE.md` still names `normalize_language`: left to the project lead.
