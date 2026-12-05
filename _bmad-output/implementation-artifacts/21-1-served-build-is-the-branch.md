# Story 21.1: The served build is the branch's (closes #735)

Status: done

## Story

As the maintainer,
I want a local E2E gate to run the code of the branch it checks,
so that a green gate means something, without rebuilding everything each time.

## Context

Epic 19 retrospective action A1 (Q1, decided 2026-11-27); epic 21 decision D1 (approved by the project lead, 2026-12-05). First story of Epic 21, alone before every other one: its fix is what makes the later local E2E gates trustworthy.

**The bug (#735, seen 2026-11-26 in story 20-4).** `scripts/e2e-reset.sh` runs `docker compose -f tests/e2e/docker-compose.test.yml up -d --build mybibli`. The `Dockerfile` builder stage compiles with two BuildKit cache mounts (#717): `id=mybibli-cargo-registry` and `id=mybibli-target` (`/app/target`), shared by every build on the machine, every worktree included. The cache held `target/` artifacts built from another worktree, with mtimes newer than this worktree's sources: cargo judged the `mybibli` crate fresh and rebuilt nothing, and the stack served an old binary. Workaround since then (CLAUDE.md, memory-guard section): build `--no-cache` when switching worktrees.

What exists (read on `main`):
- **Build identity (#447 / #449).** The `Dockerfile` builder stage already declares `ARG MYBIBLI_BUILD_SHA` + `ENV MYBIBLI_BUILD_SHA=$MYBIBLI_BUILD_SHA` before the `cargo build`; `src/lib.rs::build_identity()` reads it with `option_env!("MYBIBLI_BUILD_SHA").unwrap_or("unknown")` and the startup line logs a 7-character `commit`. `release.yml` passes `MYBIBLI_BUILD_SHA=${{ github.sha }}`. Nothing else passes it: the E2E compose file, `e2e-reset.sh` and the `_gates.yml` e2e job (`docker compose … up -d --build --wait`) build with "unknown".
- **`/health`** (`src/routes/mod.rs::health_check`): `200 "ok"` when `SELECT 1` succeeds, `503 "db unavailable"` otherwise. Its body is read by outside monitors (the production blackbox probe, see memory note): it must not change.

**Why the stamp also fixes the root cause.** `option_env!` makes rustc record `MYBIBLI_BUILD_SHA` as an environment dependency of the `mybibli` crate: cargo rebuilds the crate whenever the value changes, from the sources actually copied into the build, whatever the cache's mtimes say. A stamp that changes with the code therefore forces the rebuild that #735 missed; the `/health` comparison catches anything left (a stamp that did not change while the code did, a cache from a future layout).

## Decisions

- **D1 — build stamp, shown on `/health`, checked by the reset script.** *(Epic 21 D1, approved by the project lead, 2026-12-05.)* The image is built with the commit (`MYBIBLI_BUILD_SHA` build argument, `unknown` when absent); `/health` shows it; `scripts/e2e-reset.sh` compares it with the checked-out code and rebuilds `--no-cache` only on a mismatch or on `unknown`. The CLAUDE.md sentence "build `--no-cache` when switching worktrees" goes.
- **D2 — how `/health` shows it (technical, no user-visible copy).** A response header `X-Mybibli-Build: <stamp>` on every `/health` answer (200 and 503); the body stays exactly `ok` / `db unavailable`, so monitors and probes are unaffected. No other route carries it.
- **D3 — the stamp of a local build.** `git rev-parse HEAD` for a clean tree; for a tree with changes (tracked edits or untracked files not ignored), `<HEAD>-dirty-<12 hex>` where the hex is the start of a SHA-256 over `git diff HEAD --binary` and the content of the untracked, non-ignored files. Two different dirty states get two stamps; the same state gets the same stamp (the cached build is reused). Computed by one shell function, `build_stamp`, in `scripts/e2e-build-stamp.sh` (sourced by `e2e-reset.sh`, runnable alone to print the stamp).
- **D4 — CI.** The `_gates.yml` e2e job passes `MYBIBLI_BUILD_SHA=${{ github.sha }}` to its compose build; `release.yml` is unchanged (it already stamps).

## Acceptance Criteria

1. **Given** the E2E compose file **Then** the `mybibli` service passes `MYBIBLI_BUILD_SHA: ${MYBIBLI_BUILD_SHA:-unknown}` as a build argument; the `Dockerfile` keeps its ARG/ENV pair (comment updated: the stamp also forces cargo to rebuild the crate, #735).
2. **Given** a running binary **Then** `GET /health` answers `X-Mybibli-Build` = `build_identity().commit` (full value, not shortened) with an unchanged body and status; a unit test checks the header on the 200 path (router test on a live pool or the handler with a healthy pool) and on the 503 path (unreachable lazy pool), and that the body is still `ok` / `db unavailable`.
3. **Given** `scripts/e2e-reset.sh` **Then** it computes the stamp (D3), exports `MYBIBLI_BUILD_SHA`, tears down and brings the stack up as today, waits for readiness, then reads `X-Mybibli-Build` from `/health`; when it differs from the stamp or is `unknown`, it prints why, runs `docker compose … build --no-cache mybibli`, restarts the service, waits again and compares once more; a second mismatch exits non-zero with both values printed. A match prints the stamp and changes nothing else.
4. **Given** the CI e2e job **Then** its build carries `github.sha` (D4); the job is otherwise unchanged.
5. **Given** CLAUDE.md **Then** the memory-guard section's sentence about #735 and `--no-cache` is replaced by the new behaviour (the stamp, the automatic `--no-cache` fallback); `docs/` that mention the workaround (grep `no-cache`) are aligned.
6. **Tests.** `bash -n` on both scripts; a unit-style check of `build_stamp` run on a temporary git repository (clean → the commit; an edit → `-dirty-` + hex; the same edit twice → the same stamp; a different edit → a different stamp) as a shell test called from a Rust integration test or a script under `scripts/tests/` — whichever the repo already uses for shell checks (`tests/e2e/vcode-literals.sh` style is acceptable); the existing `commit_is_never_empty` / `identity_is_stable_across_calls` still pass.
7. **Shown once by hand** (recorded in the Dev Agent Record): two worktrees on different commits sharing the BuildKit cache; each `e2e-reset.sh` serves its own stamp (read from `/health`); then a dirty edit in one worktree, reset again, a new stamp served. Every heavy step under `flock -w 10800 /tmp/station-heavy.lock mem-guard …`.

## Tasks / Subtasks

- [x] `/health` header + unit tests (AC2)
- [x] Compose build argument, Dockerfile comment (AC1)
- [x] `scripts/e2e-build-stamp.sh` + `e2e-reset.sh` comparison and fallback (AC3)
- [x] `_gates.yml` build argument (AC4)
- [x] Shell checks (AC6)
- [x] CLAUDE.md and docs (AC5)
- [x] Manual proof with two worktrees (AC7)

## Dev Notes

### Guardrails

- Do not change the `/health` body or status codes (probes read them).
- Do not move or rename the BuildKit cache mounts: the shared cache is what keeps a reset short (#717). This story makes it safe, it does not remove it.
- `e2e-reset.sh` keeps working without git (e.g. an exported tarball): no git → stamp `unknown` → the `--no-cache` path, with a message.
- Station rules: heavy commands (image builds, resets, Playwright, full `cargo test`) under `flock -w 10800 /tmp/station-heavy.lock mem-guard …`, one at a time, `free -g` ≥ 8 GB available first; the E2E stack on ports 18080 / 9090 (`E2E_HOST_PORT=18080`), the Rust test DB on 3317; never touch kesh containers, port 3307 or `kesh_*` databases.

### Couplings (Rule #24)

- Only this story touches `scripts/e2e-reset.sh`, the `Dockerfile`, `tests/e2e/docker-compose.test.yml`, `_gates.yml` and `health_check`. Later stories only use the script.

### References

- #735; `_bmad-output/implementation-artifacts/epic-19-retro-2026-11-27.md` (A1, Q1); `_bmad-output/planning-artifacts/epics.md` Epic 21 (D1, Story 21.1).
- #447 / #449 (build identity), #717 (BuildKit cache mounts).

## Senior Developer Review (AI)

### Review pass 1 (2026-12-05, independent reviewer)

No High. Two Medium, seven Low.
- **M1 (fixed)** — without git the stamp was `unknown`, the value a cached build may carry, and `--no-cache` does not empty BuildKit cache mounts: the fallback rebuilt and checked nothing. Now a tree without git gets a one-off stamp `unknown-<ns>-<pid>`, so cargo rebuilds the crate and the comparison means something.
- **M2 (fixed)** — the docs presented `--no-cache` as the remedy. The script header, CLAUDE.md and the fallback now say the stamp is the protection; the mismatch fallback rebuilds with a fresh one-off stamp suffix (`-rebuild-<ns>`) and `--no-cache`; a stack started by hand is told to pass `MYBIBLI_BUILD_SHA=$(scripts/e2e-build-stamp.sh)`.
- **L1 (fixed)** — an untracked directory (nested worktree) or link made `cat` fail; untracked entries now count by name, and by content only when they are regular files; the stamp falls back to `unknown` if the digest is malformed. Test case added.
- **L2 (fixed)** — `git diff` read with `--no-ext-diff --no-textconv --no-color`.
- **L3 (fixed)** — `/health` derived from the origin of `E2E_APP_URL` (any path), `E2E_HEALTH_URL` override.
- **L4 (fixed)** — `curl --max-time 10` on the wait loop and the stamp read.
- **L5 (accepted)** — the tests call `health_response(bool)`, not `health_check` with a pool: building an `AppState` in a unit test is the 29-copy problem of #697 (story 21-5); the wiring is one line.
- **L6 (fixed)** — an empty stamp (Docker build without the argument) read as `Some("")`; `commit_or_unknown` maps it to `unknown`, unit-tested.
- **L7 (kept)** — `epic-21: in-progress` is set by the epic's first story PR, as 20-1 did for epic 20 (project practice).
### Review pass 2 (2026-12-05, same reviewer)

No Medium or above; M1 and M2 confirmed fixed. Three Low, all fixed: a doc comment moved back onto `commit_is_never_empty`; an untracked link now counts by its target; these Completion Notes aligned with the fixes. The story is clean (Rule #6).

- `bash -n scripts/e2e-reset.sh` now runs inside `scripts/test-e2e-build-stamp.sh` (CI).

## Dev Agent Record

### Agent Model Used

Claude Opus 5.5 (claude-opus-5-5)

### Debug Log References

- `cargo test --lib routes::tests::health` — 2 passed.
- `bash scripts/test-e2e-build-stamp.sh` — all cases pass (clean, ignored file, tracked edit, same edit, other edit, untracked file and its content, subdirectory, outside git, script run alone).
- `cargo clippy --all-targets -- -D warnings` (station lock + mem-guard) — clean.

### Completion Notes List

- **D2 kept as planned:** the stamp travels in `X-Mybibli-Build` on both `/health` answers; body and status unchanged (`health_response`, pure, unit-tested on both paths).
- **The stamp is also the fix of the root cause:** `option_env!("MYBIBLI_BUILD_SHA")` is an env dependency of the crate, so a new stamp makes cargo rebuild it from the copied sources whatever mtimes the shared `mybibli-target` cache holds. The `/health` comparison checks it; on a mismatch the fallback rebuilds with a fresh stamp (review pass 1, M1/M2).
- **Wizard job stamped too** (`_gates.yml`), for consistency with the e2e job; harmless.
- **Manual proof (AC7), 2026-12-05, every step under `flock … mem-guard`, stack on 18080:**
  1. worktree A (`main` repo, story commit, clean) → served `cbeec317…` = its stamp;
  2. worktree B (`/home/gcorbaz/devel/mybibli-735b`, detached, one more commit editing `src/routes/mod.rs`) → served `48f9cd99…` = its stamp, from the same BuildKit cache;
  3. back to A → served `cbeec317…` again (the case of #735: the cache last held B's build);
  4. A with an uncommitted edit of `src/lib.rs` → served `cbeec317…-dirty-59aab66e2510`.
  No step needed the `--no-cache` fallback. The mismatch fallback was not triggered by hand: it re-stamps (`-rebuild-<ns>`), runs `build --no-cache`, `up --force-recreate` and the same comparison; its syntax is checked by `bash -n` in CI. A tree without git no longer has a special path (one-off stamp). Worktree B removed afterwards.
- Commits on the story branch were rebased onto `main` after the planning PR (#764) merged.

### File List

- `src/routes/mod.rs` — `health_response`, `BUILD_HEADER`, two unit tests
- `scripts/e2e-build-stamp.sh` (new) — `build_stamp`
- `scripts/test-e2e-build-stamp.sh` (new) — shell test, wired into `_gates.yml`
- `scripts/e2e-reset.sh` — stamp, comparison, `--no-cache` fallback
- `tests/e2e/docker-compose.test.yml` — build argument
- `Dockerfile` — comment
- `.github/workflows/_gates.yml` — stamp on the e2e and wizard builds; stamp test step
- `CLAUDE.md` — memory-guard section
- `_bmad-output/implementation-artifacts/sprint-status.yaml` — 21-1 → review
