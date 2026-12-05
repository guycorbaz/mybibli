# Story 21.8: Drain the Lows — scan and forms (closes #661, #665, #667, #669, #672, #679)

Status: ready-for-dev

## Story

As a librarian,
I want the small faults found in the epic 17 reviews fixed,
so that scanning and typing codes behave the same in every case.

## Context

Epic 21 (`_bmad-output/planning-artifacts/epics.md`, Story 21.8), decisions D12, D13, D16 approved by the project lead on 2026-12-05 (Rule #24 "drain the Lows"). Read each issue in full (`gh issue view 661 665 667 669 672 679`): the item numbers below refer to their lists. Read CLAUDE.md "V-code reading (story 17-1)", "One ISBN rule (story 17-3)", "Typed UPC check (story 17-4)", "Title id search (story 17-5)", "Irregular scanned code (story 16-5)".

**This branch starts from `story/21-4-rust-markup-text-translated`** (PR open, not merged yet): 21-4 added the `rust_markup_text_is_localized` check to `src/templates_audit.rs`; this story adds the `field_refusal` slot-id check after it. It is rebased on `main` once 21-4 merges.

## Decisions (approved, 2026-12-05)

- **D12 (#661 item 1):** a lowercase L-code (`l0042`) is read as `L0042` everywhere a V-code is already read case-blind (positive shape: `[lL]` + exactly 4 digits), never rewritten otherwise; the duplicate-scan guard compares codes case-blind.
- **D13 (#667):** `GET /api/v1/titles?q=%23<id>` answers an empty page for `page > 1`; the web type-ahead is unchanged.
- **D16 — accepted without code, said in each closing comment** (do not change them): #665 (all four items), #667 (type-ahead per prefix, `#42` always an id, reading order, coverage), #669 items 1–6 (item 7 was fixed by story 19-4), #672 items 1, 4–8, #679 items 4, 8, 9.
- No new copy is planned: every message involved exists. If an item needs a new or reworded message, implement your best proposal (EN/FR/DE/IT) and list it as an open question (Rule #25).

## Acceptance Criteria

1. Fixed:
   - #661 items 1, 2, 3, 5 — lowercase L-codes read as L-codes (D12); the duplicate-scan guard (`static/js/scan-field.js`, `DUPLICATE_SCAN_WINDOW_MS`) compares codes case-blind; a `POST /loans` route test with `v0042`; the catalog scan's code messages in the request locale.
   - #667 — the API answer for `page > 1` on a `#<id>` query (D13).
   - #669 items 8 (a prefixed ISBN with a wrong check digit reaches the checksum message), 9 (that message in the request locale), 10 (the expected-tome form names a check-digit error), 11 (refusals logged below `error`), 12 (a separator-only ISBN refused on the wish list).
   - #672 items 2 and 3 — `create_from_code` takes the request locale; the post-save display shows ISSN and UPC.
   - #679 items 1, 2, 3, 5, 10 — `aria-invalid` on a refused field (and cleared when the refusal goes); the refusal slot emptied when a request starts, the "keep as entered" box kept; the UPC slot emptied on a media-type change; the templates audit checks every `field_refusal` slot id exists in a template; `hx-sync="this:replace"` on the wish-list preview.
2. Each fix has its unit test; the visible ones have an E2E case (lowercase L-code on `/catalog`, the prefixed ISBN with a wrong check digit, `aria-invalid` set and cleared) in a new spec of this story (own spec id, `VCODE_BLOCKS` entry if it needs V-codes, own L-codes — check the `freeLcodePair` ranges in use: bucket 9 400–498 (21-4), 600–798 (21-3), 800–998 (epic20-smoke)).
3. In the story's Dev Agent Record, a table: issue → item → fixed (where, test) or accepted (D16); it becomes the closing comments.
4. `src/templates_audit.rs` is ~1 850 lines: split it (e.g. move the Rust-markup checks into a submodule) before adding the slot-id check, so it stays under 2 000 (Rule #12); no check's behaviour changes in the split.

## Dev Notes

- Rule #20: L-code reading is a positive shape (`[lL]` + 4 ASCII digits); everything else untouched. Rule #21: emptying a slot never moves focus.
- No `cargo fmt`. Station rules (shared machine, mandatory): every heavy command — first build of this worktree, full `cargo test`, `cargo clippy --all-targets`, `./scripts/e2e-reset.sh`, Playwright — as `flock -w 10800 /tmp/station-heavy.lock mem-guard <command>`, one at a time, after `free -g` shows ≥ 8 GB available. `CARGO_TARGET_DIR=/home/gcorbaz/devel/.wt-targets/21-8`. Rust DB tests on 3317 (shared, reuse, never stop or recreate), `DATABASE_URL=mysql://root:root_test@127.0.0.1:3317/mybibli_rust_test`, `SQLX_OFFLINE=true`. E2E stack on 18080, shared: reset and run inside one `flock`, then `docker compose -f tests/e2e/docker-compose.test.yml down -v`. Never touch containers named `kesh-*`, ports 3306/3307 or `kesh_*` databases. Playwright browsers only with `PLAYWRIGHT_SKIP_BROWSER_GC=1`. Use a private log directory, not the shared scratchpad.

## Dev Agent Record

### Agent Model Used

### Completion Notes List

### File List
