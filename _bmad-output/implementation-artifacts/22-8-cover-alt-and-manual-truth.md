# Story 22.8: Cover alt text in the reader's language, and the manual tells only the truth

Status: review

Closes #773, #785. Epic 22, decisions D10 (#773) and D11 (#785).

## Story

As a reader of mybibli or of its manual,
I want every cover described in my language and every documented feature to exist,
so that neither the page nor the manual misleads me.

## Acceptance Criteria

1. The cover's `alt` comes from `cover.alt_text` in the request locale, on every page that shows a cover (title page, title cards of the home page and of the HTMX search fragment, similar titles).
2. `src/templates_audit.rs` refuses a literal word next to an interpolation in a template `alt` / `aria-label` / `title` / `placeholder` value, with its own planted-case test; every hit is fixed or allow-listed with its reason.
3. The manual (EN, FR) and `docs/dockerhub-overview.md` are corrected per D11: BDGest is not a working source, mybibli prints no location label, K10plus only completes zones; eight sources answer. The PDFs are rebuilt in 22.11.
4. An E2E case reads a cover's `alt` in English and in French.

## Decisions (Rule #25)

- **D-22-8-1 — the setup wizard's progress dots (found by the new audit rule).** The audit found a second hit: the four progress dots of the first-launch wizard are named in English on every page (`Step 1: {label} (current)`). Fixed rather than allow-listed, with new copy (pending the lead's approval — blocks the merge):

  | Key | en | fr | de | it |
  |---|---|---|---|---|
  | `setup.progress_step_current` | Step %{n}: %{label} (current) | Étape %{n} : %{label} (en cours) | Schritt %{n}: %{label} (aktuell) | Passo %{n}: %{label} (in corso) |
  | `setup.progress_step_completed` | Step %{n}: %{label} (completed) | Étape %{n} : %{label} (terminée) | Schritt %{n}: %{label} (abgeschlossen) | Passo %{n}: %{label} (completato) |
  | `setup.progress_step_upcoming` | Step %{n}: %{label} (upcoming) | Étape %{n} : %{label} (à venir) | Schritt %{n}: %{label} (ausstehend) | Passo %{n}: %{label} (da completare) |

  The English names are unchanged; "Étape" / "Schritt" / "Passo" follow the wizard's existing step titles.

- The manual's label section now says mybibli reads the labels and the reader prints them with any Code-128 software, the next free number being on the Health tab (D11 wording, EN and FR).

## Tasks

- [x] `crate::utils::cover_alt(lang, title)`; the cover macro takes `lang` (title page, title card via `card_lang`, similar titles) — AC1.
- [x] Audit rule `no_literal_word_next_to_an_interpolation_in_named_attributes` + planted cases `literal_word_next_to_interpolation_reads_the_shapes` — AC2.
- [x] Setup progress dots built in Rust (`progress_steps`), template looped; unit test — D-22-8-1.
- [x] Manual EN/FR (02-configuration labels and scanner symbology, 05 provider table note, 99 glossary) and `docs/dockerhub-overview.md` — AC3 (PDFs built locally to check, not committed: 22.11).
- [x] E2E: `cover-image.spec.ts` (alt on the librarian's page, then a French visitor in a fresh context), `setup-wizard.spec.ts` (dot names) — AC4.

## Dev Agent Record

- Tests: `cargo test --lib -- templates_audit utils::tests::cover_alt routes::setup` 43 passed; tsc and the three grep gates OK; manual builds (EN + FR).
- The French E2E reader is an anonymous visitor in its own context (`Accept-Language: fr`): no shared user's language is changed (Rule #23).

### File List

- src/utils.rs, src/templates_audit.rs, src/routes/setup.rs
- templates/components/cover.html, title_card.html, similar_titles.html, setup_progress.html; templates/pages/title_detail.html
- locales/{en,fr,de,it}.yml
- docs/manual/{en,fr}/02-configuration.tex, 05-metadata-providers.tex, 99-glossary.tex; docs/dockerhub-overview.md
- tests/e2e/specs/journeys/cover-image.spec.ts, setup-wizard.spec.ts
