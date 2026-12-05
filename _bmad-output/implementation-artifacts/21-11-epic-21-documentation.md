# Story 21.11: Documentation (epic 21)

Status: review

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

Claude Opus 5.5 (claude-opus-5-5), technical writer agent, 2026-12-05.

### Completion Notes List

- **AC1 (D15)** — `12-operations-debugging.tex` (en/fr) § Log levels rewritten from `src/main.rs`: the level is set in Admin → System → Logging; the first start stores `info` (migration `20260522000000`); `MYBIBLI_LOG_LEVEL` (or `RUST_LOG`) sets only the lines of a start before `AppSettings::load_from_db`, then the reconcile swaps to the stored value at every start — the env value is never copied into the DB, so even a fresh install runs at the stored `info` after the start. The old text ("the env var only matters on a fresh install before the first save") was wrong; replaced. New subsection "Logging a start in detail" (`docker compose up -d` + a grep for the reconcile line). Button name corrected to **Save logging settings** / **Enregistrer la journalisation**. `01-installation.tex` env-var row of `MYBIBLI_LOG_LEVEL` says the same. `README.md`, `.env.example` (both `RUST_LOG` and `MYBIBLI_LOG_LEVEL` comments) and — beyond the AC, comment only — `docker-compose.yml` (its comment said "set the variable and restart the container" for an investigation) agree.
- **AC2** — `07-backup-restore.tex` (en/fr): "What the file holds" (covers up to the snapshot's highest title number, Trash included); "A cover written during the backup" rewritten (D3 from 1.30.0; a purge during a backup leaves its files, listed by the next check; older archives: the after-restore case and how the check blocks it); Cover check: new paragraph "The purge removes cover files" (three paths, after the commit, regular `<number>.jpg` only, skipped during a backup or once a restore started, failure logged), intro and "first check" now say "before 1.30.0", the interrupted-repair answer (approved copy `admin.covers.repair.interrupted`), the unreadable-next-id line (approved copy `admin.covers.next_id_unreadable`), the after-restore paragraph limited to backups older than 1.30.0. `02-configuration.tex` auto-purge setting points to it. `10-troubleshooting.tex`: no passage on the purge or the backup-time cover — unchanged.
- **AC3** — `02-configuration.tex` (en/fr): new subsection "When a change is refused" (location edit form: field refusals under their fields, conflict above the form with the approved `location.version_conflict` copy); L-code format bullet: lowercase `l`. `03-usage.tex` (en/fr): series conflict sentence (`series.version_conflict`) in "The number of volumes and expected tomes"; new bullet "L-codes in any case" in "Typing codes by hand"; duplicate-scan guard "case does not matter" (D12).
- **AC4** — `01-installation.tex` `MYBIBLI_TRUSTED_PROXIES` row (en/fr): an IPv4-mapped peer matches the IPv6 networks as well as the IPv4 ones; the startup line *client address resolution configured* lists the networks.
- **AC5** — CLAUDE.md: cover purge (21-2), lazy anonymous minting (21-7) and the build stamp / `X-Mybibli-Build` (21-1) were already described. Added in "E2E Test Patterns": `confirmModal` / `confirmAdminModal` and the `modal-confirm-clicks.sh` gate (HTMX wait strategies), `restoreUserLanguage` + `english-literals.sh` + `gates-selftest.sh` (i18n paragraph, replacing "sweep and CI gate: #760"), the two helpers in the helper list.
- **AC6 (Rule #26)** — commands this story adds or changes, run once on the E2E stack (`E2E_HOST_PORT=18080`, one `flock … mem-guard` invocation: `./scripts/e2e-reset.sh` → commands → `docker compose -f tests/e2e/docker-compose.test.yml down -v`; only the compose file adapted):
  1. `docker compose logs mybibli | grep "reconciled tracing filter"` on the stack as reset (`RUST_LOG=mybibli=debug`, stored `info`): one line `Fix #308: reconciled tracing filter to DB-persisted log_level`, `from_env: mybibli=debug`, `to_db: info`; exit 0.
  2. `MYBIBLI_LOG_LEVEL=mybibli=debug` added (override compose file), then `docker compose up -d`: exit 0, the container recreated with the variable (`printenv` → `mybibli=debug`); the same grep: the reconcile line again (exit 0); 6 DEBUG lines before it, 0 after — the variable governs the start only, as written.
  3. Check of the env-var-table text (no command in the manual): the startup line reads `client address resolution configured (an IPv4-mapped peer also matches the IPv6 networks)`, `networks: none`.
  Reset exit 0 (build stamp `1da70b88…-dirty-3436e6000289` checked by the script); `down -v` exit 0. No destructive command added.
- **AC7** — `docs/manual/build.sh` (all) run once at the end: exit 0, no undefined reference in the final passes. The build writes `docs/manual/mybibli-manual-{en,fr}.pdf` (tracked); `{en,fr}/main.pdf` are intermediate and git-ignored (`docs/manual/.gitignore`), so the committed PDFs are the two top-level ones (the AC names `main.pdf`).
- **AC8** — no release documentation touched (chapters 1 / 8 "What's new", README status, website, ROADMAP).

### Gaps and items to check

- **21-8 not merged:** lowercase L-codes (catalog page, home scan field, search; `[lL]` + exactly four digits) and the case-blind duplicate-scan guard are described as approved in D12 (`03-usage.tex` typed codes + scan-existing-vcode, `02-configuration.tex` L-code bullet). Check against the code once 21-8 merges. D13 (`GET /api/v1/titles?q=%23<id>&page=2` empty page) and the prefixed-ISBN check-digit message are not described: the manual's API chapter does not document `#<id>` search, nor the prefixed-ISBN case.
- Not described (no manual passage covers them): the tree count "1 volume" / "3 volumes" (21-4), the minimal error page in the user's language (21-4), lazy anonymous minting / dead cookie (21-7, behind the scenes).
- `08-upgrade-migration.tex` (1.29.0 notes) still says the first cover check lists the files left by purged titles — historical, left for the release notes.

### Review pass 1 (2026-12-05)

One Medium, six Lows, all fixed:
- **M1** `docs/dockerhub-overview.md`: `MYBIBLI_LOG_LEVEL` taken out of the "one-shot seeding path" list (only the provider keys and the health timeout are seeded from env); a sentence says it only sets the level of the start, then the level saved in Admin → System → Logging (`info` from the first start) applies. Grep of README / website / docs: no other "seed" wording on it.
- **L2** `01-installation.tex` row: "Log level of the start." / "Niveau de journalisation du démarrage."
- **L3** `07-backup-restore.tex` (two places, en/fr): covers kept are those whose number is not above the highest title number of the database in the file (Trash included).
- **L4** same chapter: the purge also leaves files while a cover repair runs (it holds the backup guard).
- **L5** `02-configuration.tex` L-code bullet: lowercase `l` only in a scan field or the search; the location create form still requires an uppercase `L`.
- **L6** FR apostrophes: the series-conflict quote in `fr/03-usage.tex` now uses straight apostrophes like the rest of the FR manual (and its twin in `fr/02-configuration.tex`, already straight). The older `d’au moins` quote (story 20-3) is left as it was.
- PDFs rebuilt once (`docs/manual/build.sh` under `flock … mem-guard`).

### File List

- CLAUDE.md
- README.md
- .env.example
- docs/dockerhub-overview.md
- docker-compose.yml (comment only)
- docs/manual/en/01-installation.tex, docs/manual/fr/01-installation.tex
- docs/manual/en/02-configuration.tex, docs/manual/fr/02-configuration.tex
- docs/manual/en/03-usage.tex, docs/manual/fr/03-usage.tex
- docs/manual/en/07-backup-restore.tex, docs/manual/fr/07-backup-restore.tex
- docs/manual/en/12-operations-debugging.tex, docs/manual/fr/12-operations-debugging.tex
- docs/manual/mybibli-manual-en.pdf, docs/manual/mybibli-manual-fr.pdf
- _bmad-output/implementation-artifacts/sprint-status.yaml
- _bmad-output/implementation-artifacts/21-11-epic-21-documentation.md

### Review pass 2

No Medium+. Two Lows fixed by hand: the stale `docker-compose.dev.yml` log-level comment (same defect as D15 fixed in `docker-compose.yml`); FR agreement "RUST_LOG … est lu" in `fr/12-operations-debugging.tex`. PDFs rebuilt after 21-8 merges (the lowercase L-code passages are checked against the merged code then).
