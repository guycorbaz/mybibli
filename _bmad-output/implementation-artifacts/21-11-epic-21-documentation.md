# Story 21.11: Documentation (epic 21)

Status: ready-for-dev

## Story

As a reader of the manual,
I want it to match what v1.30.0 does,
so that I am not misled.

## Context

Epic 21 (`_bmad-output/planning-artifacts/epics.md`, Story 21.11), decision D15 (approved 2026-12-05), Rule #26. Docs-only story: no application code. What changed in epic 21 (merged unless noted; read the story files under `_bmad-output/implementation-artifacts/21-*.md` and the PR descriptions `gh pr view 765 766 768 769 770 771 772 775`):

- 21-1 (#735): the E2E reset stamps the build and checks `X-Mybibli-Build` from `/health` (maintainer-facing; CLAUDE.md already updated in that story).
- 21-2 (#744, #756, #752): the purge (scheduled, startup, Trash permanent delete) removes the purged titles' cover files `<id>.jpg` (not while a backup holds the guard: then counted skipped); a backup archives only covers whose id is ≤ the newest title id in its snapshot (the "cover downloaded during a backup" case of #756 is gone for backups written from v1.30.0); the cover check reports an unreadable next title id on its own line; an interrupted repair shows the counts reached.
- 21-3 (#743, #732): the series and location edit forms answer on the form — a version conflict re-renders the form with the latest values and a message above it; location refusals show under their field.
- 21-4 (#761, #737): the location tree count reads "1 volume" / "3 volumes"; the minimal error page reads in the user's language.
- 21-5: test-only.
- 21-6: test-only (`confirmModal`, E2E gates) — CLAUDE.md "E2E Test Patterns" mention.
- 21-7 (#699, #702–#704): anonymous sessions are stored only when the answer carries the CSRF token (lazy minting); a dead session cookie on a form is treated like no cookie; a failed login keeps a usable page; `MYBIBLI_TRUSTED_PROXIES`: IPv4-mapped peers match IPv6 networks, the startup log lists the networks — threat model and CLAUDE.md already updated in that story; the manual's env-var table row for `MYBIBLI_TRUSTED_PROXIES` may need one sentence.
- 21-8 (in review, D12/D13): a lowercase L-code (`l0042`) is read as `L0042` wherever a V-code is read case-blind; the duplicate-scan guard is case-blind; a scanned ISBN with a wrong check digit gets the check-digit message; `GET /api/v1/titles?q=%23<id>&page=2` answers an empty page.
- 21-9: error copy reworded (no doc impact beyond `docs/error-message-style.md`, done).
- **D15 (#552):** the manual says the log level is set in Admin → System → Logging; `MYBIBLI_LOG_LEVEL` applies only until the first boot has stored it (`migrations/20260522000000_settings_log_level.sql` seeds `log_level = 'info'`; check `src/main.rs`'s reconcile to describe precisely when the env value is used). README and `.env.example` agree. No code change.

## Acceptance Criteria

1. `docs/manual/{en,fr}/12-operations-debugging.tex` says where the log level is set (D15); `README.md` and `.env.example` say the same.
2. `docs/manual/{en,fr}/07-backup-restore.tex` (and `10-troubleshooting.tex` if it covers covers): the purge now removes cover files (and when it skips them); the "cover downloaded during a backup" / #756 after-restore case is described as fixed for backups written from v1.30.0 (older archives may still carry it — say how the cover check handles it); the cover check's unreadable-next-id line and the interrupted repair are described where the cover check is.
3. The forms (series / location edit conflict and refusals) and lowercase L-codes are described where the manual covers those screens (`03-usage.tex` …) — briefly, in the manual's style.
4. The env-var table (`01-installation.tex`, `sec:env-vars`): `MYBIBLI_TRUSTED_PROXIES` row says IPv4-mapped peers match IPv6 networks and the startup log lists them, if the row describes matching.
5. CLAUDE.md Key Patterns: check that cover purge (21-2), lazy anonymous minting (21-7), the build stamp / `X-Mybibli-Build` (21-1) and `confirmModal` + E2E gates (21-6) are described; add what is missing, concisely, in the existing paragraphs.
6. Rule #26: every command the manual asks the reader to copy **that this story adds or changes** is run once, exactly as written, on the E2E stack (`E2E_HOST_PORT=18080`), and the story says which and the result. Destructive steps chained behind their checks with `&&`.
7. The PDFs are rebuilt once (`docs/manual/{en,fr}/main.pdf`; find the build command in the repository — Makefile, script or a README under docs/manual — and use it) and committed.
8. Release documentation (Rule #19, v1.30.0) is NOT done here: it is done at release time.

## Dev Notes

- EN and FR versions must say the same thing. Write in the manual's existing style; FR uses typographic apostrophes as the rest of the FR manual does (check).
- Station rules (shared machine, mandatory): every heavy command — `./scripts/e2e-reset.sh`, a LaTeX build of both manuals if it is heavy — as `flock -w 10800 /tmp/station-heavy.lock mem-guard <command>`, one at a time, after `free -g` shows ≥ 8 GB available; E2E stack on 18080 is shared: reset, run your commands, and `docker compose -f tests/e2e/docker-compose.test.yml down -v` inside one `flock` invocation. Never touch containers named `kesh-*`, ports 3306/3307 or `kesh_*` databases. Logs in a private directory (`mktemp -d`).

## Dev Agent Record

### Agent Model Used

### Completion Notes List

### File List
