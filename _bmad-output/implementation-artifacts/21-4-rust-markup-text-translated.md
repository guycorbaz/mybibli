# Story 21.4: Visible text built in Rust is translated (closes #761, #737)

Status: ready-for-dev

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

### Completion Notes List

### File List
