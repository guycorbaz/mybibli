# Story 21.4: Visible text built in Rust is translated (closes #761, #737)

Status: review

## Story

As a librarian reading mybibli in French, German or Italian,
I want no English left in markup built by the server,
so that every page reads in my language.

## Context

Epic 21 (`_bmad-output/planning-artifacts/epics.md`, Story 21.4), decisions D6, D7 and the copy below, approved by the project lead on 2026-12-05. Epic 20 retrospective action B3.

- #761: `src/templates_audit.rs` (story 19-1, #698) reads the production part of every `src/**/*.rs` (before the test module, line comments blanked) and refuses literal `aria-label` / `title` / `alt` / `placeholder` values and inline styles in Rust-built markup — but not visible text in an HTML text node built with `format!`.
- #737: the location tree row on `/locations` writes the volume count as a hard-coded `"{n} vol"` in `src/routes/locations.rs`, `render_node_at_depth` (story 20-5 tree markup) — outside `t!()`, no plural.
- **This branch starts from `story/21-3-forms-answer-on-the-form`** (not yet merged; it owns the edit handler and edit page of `src/routes/locations.rs`). This story owns `render_node_at_depth` only. It is rebased on `main` once 21-3 merges.

## Decisions (approved by the project lead, 2026-12-05)

- **D6 (#737):** the tree count reads "3 volumes" / "1 volume" in full, with a plural, instead of "3 vol".
- **D7 (#761):** the templates audit refuses, in production Rust markup, a literal word next to an interpolation inside an HTML text node built with `format!`; deliberate cases go through a named allowlist, empty at the start, each entry commented.
- **Copy:**

  | Key | EN | FR |
  |---|---|---|
  | `location.tree.volume_count_one` | %{count} volume | %{count} volume |
  | `location.tree.volume_count_other` | %{count} volumes | %{count} volumes |

  DE / IT translated here (reviewed in the PR): DE `%{count} Band` / `%{count} Bände`; IT `%{count} volume` / `%{count} volumi`. Check how the project already chooses `_one` / `_other` (grep `_one:` in `locales/en.yml` and its Rust helper) and reuse it; zero takes `_other` ("0 volumes") unless the existing helper says otherwise.

## Acceptance Criteria

1. A new check in `src/templates_audit.rs` refuses, in the production part of `src/**/*.rs` (same reading as the 19-1 checks), a `format!` (and `write!` / `concat!`-style formatting of markup, if the same helper sees them) string holding an HTML text node — text between `>` and `<` — in which a literal word (letters) sits next to an interpolation (`{…}`). A named allowlist (`ALLOWED_FORMAT_TEXT_SITES` or similar: file + a short excerpt, each with a comment saying why) holds deliberate cases; it is empty at the start unless a hit is truly deliberate (then commented and listed in the story file).
2. The check runs on today's tree: every hit is fixed in this story (through `t!()` in the request locale, new keys only if needed, each listed in the story file and in your report as a Rule #25 open question with proposed EN/FR) or listed with its reason in the story file. Language-neutral fragments (numbers alone, punctuation, codes like L-codes / V-codes / ISBNs, `—`, `·`) are not words.
3. The location tree count uses `location.tree.volume_count_one` / `_other` (four locales) in the request locale.
4. The audit's own unit test proves it refuses a planted case (`format!("<span>{n} vol</span>")`) and accepts a translated one (`format!("<span>{}</span>", t!(…))`), plus the allowlist path.
5. An E2E case reads the count on `/locations` in English and French (on a location the spec creates, with 1 and 2 volumes — singular and plural; Rule #23).
6. `cargo test --test integration locale_parity::` passes; `templates_audit` passes on the tree.

## Dev Notes

### Guardrails

- Rule #20: the audit matches a positive shape of "literal word next to `{…}` inside a text node"; false positives are allowlisted with a comment, never silenced by loosening the rule silently.
- Rule #25: any new user-visible text found by the sweep is an open question with a proposal, not an invention: implement the proposal and list it.
- Do not touch the edit handler / edit page of `src/routes/locations.rs` (story 21-3). `src/routes/locations.rs` is ~1 790 lines: keep it under 2 000 (Rule #12).
- No `cargo fmt`. Station rules (shared machine, mandatory): every heavy command — first build of this worktree, full `cargo test`, `cargo clippy --all-targets`, `./scripts/e2e-reset.sh`, Playwright — as `flock -w 10800 /tmp/station-heavy.lock mem-guard <command>`, one at a time, after `free -g` shows ≥ 8 GB available. `CARGO_TARGET_DIR=/home/gcorbaz/devel/.wt-targets/21-4`. Rust DB tests on 3317 (shared, reuse, never stop or recreate), `DATABASE_URL=mysql://root:root_test@127.0.0.1:3317/mybibli_rust_test`, `SQLX_OFFLINE=true`. E2E stack on 18080, shared: reset and run inside one `flock` (`E2E_HOST_PORT=18080 ./scripts/e2e-reset.sh` then `BASE_URL=http://localhost:18080 CI=true npx playwright test --workers=2 --no-deps …`), then `docker compose -f tests/e2e/docker-compose.test.yml down -v`. Never touch containers named `kesh-*`, ports 3306/3307 or `kesh_*` databases. Playwright browsers only with `PLAYWRIGHT_SKIP_BROWSER_GC=1`.

### Couplings (Rule #24)

- 21.8 adds a `field_refusal` slot-id check to `src/templates_audit.rs` after this story.
- Locale block `location.tree` only (plus any key the sweep needs, listed).
- E2E data: own spec id, own L-codes — check `VCODE_BLOCKS` and `freeLcodePair` ranges on this branch (21-3 uses bucket 9, 600–798; epic20-smoke 800–998).

## Dev Agent Record

### Agent Model Used

Claude Opus 5.5 (`claude-opus-5-5`).

### Completion Notes List

- **AC1 / AC4 — the check.** `src/templates_audit.rs::rust_markup_text_is_localized` reads the production part of every `src/**/*.rs` (the 19-1 `production_rust_sources`), takes the first string literal (plain or raw) of each `format!(` / `write!(` / `writeln!(` / `format_args!(`, and — only when it holds markup (`<` opening a tag) — flags a text node (after a `>` up to the next `<` or the end) holding both an interpolation (`{…}`, `{{`/`}}` ignored) and a word of two letters or more. Escapes, line continuations and character references are removed first, so `\n`, `&nbsp;`, codes (`L{n}`), numbers and punctuation are not words. Allowlist `ALLOWED_FORMAT_TEXT_SITES` (file + excerpt of the format string, each commented); a stale entry fails. Not caught (doc comment): a text node with words but no interpolation, and a literal passed as an argument. Unit tests: `format_text_check_refuses_literal_words_and_accepts_translated_text` (planted `format!("<span>{n} vol</span>")` refused, `format!("<span>{}</span>", t!(…))` accepted, raw `write!`, neutral shapes, attribute values, strings without markup, line of a multi-line macro) and `format_text_allowlist_covers_listed_sites_and_flags_stale_entries`.
- **AC2 — hits on today's tree (4) and their fate:**
  1. `src/routes/locations.rs` `render_node_at_depth` — `{n} vol` → fixed (AC3).
  2. `src/middleware/non_htmx_error_wrapper.rs` `wrap_in_minimal_shell` — `<title>Error {code}</title>` → fixed: the shell reads the `Locale` extension (the layer runs inside the locale layer) and takes `lang`, the tab title (new key `error.page_title`) and the "Home" link (existing `nav.home`, a literal text node the check does not catch, fixed with it) from the request locale; English when no locale (bare router). Unit test `the_shell_reads_in_the_request_locale`; E2E case in the new spec.
  3. `src/routes/catalog.rs` (media-type question) — `UPC {escaped_code} — {select_label}` → allowlisted: "UPC" names the code type, the same in the four locales; the question is already `scan.select_media_type`.
  4. `src/routes/titles.rs` (title card fragment) — `ISBN: {}` → allowlisted: code-type name, mirrors `templates/pages/title_detail.html` ("ISBN: {{ isbn }}").
- **AC3.** `location.tree.volume_count_one` / `_other` in the four locales (approved copy), chosen with `is_singular` — moved from `routes/home.rs` to `crate::utils::is_singular` (DRY, Rule #1; home.rs imports it). The count is shown only when > 0, so the zero case never renders. The span carries `data-volume-count="{n}"` for the spec. Unit test `tree_volume_count_reads_in_full_in_the_request_locale` (en/fr/de/it, singular and plural, nothing at 0). `src/routes/locations.rs`: 1 850 lines (edit handler / page of 21-3 untouched).
- **AC5.** `tests/e2e/specs/journeys/location-tree-count.spec.ts` (spec id `TC`, V-code block 38 added to `VCODE_BLOCKS`; L-codes bucket 9, 400–498 via `freeLcodePair`; ISBNs / V-codes from the attempt slot; two root locations of its own holding 1 and 2 volumes; language via `?lang=` — render-only, the shared user's language is never changed): reads "1 volume" / "2 volumes" (en, fr) and "1 Band" / "2 Bände" (de); second test: `/title/2000000000?lang=en|fr` answers 404 with tab title "Error 404" / "Erreur 404", `lang`, and the "Home" / "Accueil" link.
- **Gates (all green):**
  - `cargo clippy --all-targets -- -D warnings`: clean.
  - `cargo test --lib -- templates_audit routes::locations non_htmx_error_wrapper routes::home utils:: i18n`: 354 passed, 0 failed.
  - `cargo test --test integration -- locale_parity::`: 3 passed; `-- location home_ i18n`: 51 passed.
  - `cd tests/e2e && npx tsc --noEmit`: clean; `waitForTimeout` grep gate: clean; `tests/e2e/vcode-literals.sh`: exit 0.
  - E2E after `./scripts/e2e-reset.sh` (build stamp = commit 5aa446f7), `CI=true --workers=2 --no-deps`: location-tree-count, locations, forms-on-form, epic20-smoke, shelving, location-contents, home — 53 passed, 0 failed, 0 flaky.
- **Open questions (Rule #25, new copy from the sweep — implemented as proposed, to approve):**
  - `error.page_title` — EN "Error %{code}", FR "Erreur %{code}" (DE "Fehler %{code}", IT "Errore %{code}"): browser tab title of the minimal error page shown on a direct navigation that fails.
  - Reuse of `nav.home` ("Home" / "Accueil") for that page's link — existing key, no new copy.
  - The two allowlist entries (UPC, ISBN as code-type names) — confirm they are deliberate rather than to be translated.

### File List

- `src/templates_audit.rs` — new check, allowlist, unit tests.
- `src/routes/locations.rs` — translated tree count + unit test.
- `src/utils.rs` — `is_singular` (moved).
- `src/routes/home.rs` — `is_singular` removed, imported from utils.
- `src/middleware/non_htmx_error_wrapper.rs` — localized shell + unit test.
- `locales/{en,fr,de,it}.yml` — `location.tree.volume_count_one` / `_other`, `error.page_title`.
- `tests/e2e/specs/journeys/location-tree-count.spec.ts` — new spec.
- `tests/e2e/helpers/vcode.ts` — block 38 for `TC`.
- `_bmad-output/implementation-artifacts/sprint-status.yaml` — 21-4 → review, `last_updated`.

### Decisions on the open questions (project lead, 2026-12-05)

1. `error.page_title` approved: EN "Error %{code}", FR "Erreur %{code}" (DE / IT as drafted); the link reuses `nav.home`.
2. UPC and ISBN stay untranslated (code-type names): the two allowlist entries are approved.

### Review pass 1 (2026-12-05)

Independent reviewer: no Medium or High. Lows fixed: (L1) the check now reads the text before a string's first tag as a text node (`"{n} vol</span>"`), with a unit case; (L2) an allowlist entry covers its one text node (excerpt with interpolations as `{…}` compared to the reported node), no longer the whole literal — a new untranslated node beside "UPC" would fail (unit case); (L4) the stray blank line in `routes/home.rs`. Noted: `src/templates_audit.rs` is ~1 850 lines; story 21-8 adds a check there and should split it before 2 000 (Rule #12). The tree count was already hidden at zero before this story. Gates after the fixes: `templates_audit` 30 passed.
