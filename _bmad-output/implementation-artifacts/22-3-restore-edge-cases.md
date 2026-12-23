# Story 22.3: Restore edge cases (closes #740)

Status: done

## Story

As the person running the library,
I want a restore that worked to never tell me to undo it,
So that following the message never loses work.

Epic 22, decision D5. Code: `src/services/backup/restore/mod.rs`, `src/services/maintenance.rs`, `src/middleware/maintenance.rs`, `src/routes/admin_backups_restore.rs`. Independent of 22-2 (disjoint files, Rule #24); 22-4 follows.

## Acceptance Criteria

1. **Finished flag (item 1).** `Progress` carries `finished`, set right after a successful restore wrote its audit row (before it removes its journal: the audit row already makes the boot treat the journal as settled). A panic after it (the cache reloads) answers `RestoreOutcome::RestartNeeded`: maintenance stays on until a restart (`Maintenance::mark_restart_needed`, backup guard kept like a stuck restore), the modal and every page show `error.restore.restart_needed` (approved copy), no "Log in again" link. Never the "restore the safety backup by hand" text.
2. **Journal written, nothing changed (item 2).** `Progress` records the journal write; a panic between it and the first change (`mark_changed`) removes the journal **when it carries this `restore_id`**, then answers "nothing was changed" as before; maintenance ends, the guard is free. Another restore's journal (or none) is left, logged `warn`, same answer. A journal that is unreadable or could not be removed stays and the answer is **stuck** with the safety backup named (review pass 2): the next boot will act on it, so no work is entered meanwhile.
3. **Restore POST admitted (item 3).** The maintenance layer gives the restore POST an `Admission` like any request (refused with the maintenance answer while active), carried to the handler in a `RestoreAdmission` request extension; `restore_run` releases it first thing, before the restore drains. Session resolution and CSRF of that POST never run during a load.
4. **Tests.** A debug-only hook (`PANIC_AT`: file name + `PanicPoint::{AfterJournal, AfterFirstChange, InCacheReload}`) injects a panic at each point; integration tests assert outcome, journal and maintenance / guard state for each; the admission test shows a drain waits for the admitted POST until its handler releases it; the restart text is asserted on a page; `tests/backup_restore.rs` and `tests/backup_restore_maintenance.rs` stay green; locale parity.

## Decisions

- D-22-3-1: only a **restored** outcome sets `finished`. A rollback that worked and then panics in the reloads keeps the existing stuck text ("restore the safety backup by hand"): following it restores the state the library already holds, so it loses nothing; the approved copy says "The backup was restored", which would be false there. Noted for the project lead.
- D-22-3-3: no new Playwright case (Rule #3 exception): every path of this story needs a panic, which only the debug-build hook `PANIC_AT` can inject, and the E2E image is a release build. The integration tests drive the real `restore_backup` and the real router layers; `admin-backup-restore.spec.ts` (the user journey) must stay green.
- D-22-3-2: the double failure (audit row and journal removal both failing) and the reverse-proxy 504 named in #740 are manual topics (story 22-11), not code.

## Dev Agent Record

- `Progress` gains `finished` and `journal_written`; `panicked_outcome` is async (reads / removes the journal in `spawn_blocking`) and checks `finished` first.
- `Maintenance` gains `restart_needed` (+ `mark_restart_needed`, `halted()` used by the drain-timeout and guard-drop paths); `middleware::maintenance::Halt { Stuck(safety), RestartNeeded }` picks the text (`maintenance_text(Option<&Halt>, loc)`).
- The test hook `PANIC_AFTER_FIRST_CHANGE` became `PANIC_AT` with a `PanicPoint`.
- Locale key `error.restore.restart_needed` in en / fr / de / it, approved text.
- Tests: `a_panic_before_the_first_change_removes_its_journal`, `a_panic_after_the_restore_finished_asks_for_a_restart` (`tests/backup_restore.rs`); `a_restart_needed_restore_says_restart_not_restore`, `the_restore_post_is_admitted_until_its_handler_releases_it` (`tests/backup_restore_maintenance.rs`); the maintenance-text unit test covers the restart text.

## Senior Developer Review (AI)

### Pass 1 — 2026-12-23 (Blind Hunter, Edge Case Hunter, Acceptance Auditor)

No High. DE / IT lines checked byte for byte against the approved table: no finding.

Fixed:
- [Medium] No E2E and no reason written: D-22-3-3 states the Rule #3 exception (a panic is only injectable in debug builds; the E2E image is a release build).
- [Low] `finished` is set right after the `restored` audit row, before the journal removal: a panic there now asks for a restart (the boot treats a journal with an audit row as settled), not for the safety backup.
- [Low] `remove_own_journal` tells apart: removed, another restore's journal, no journal / unreadable / task failure, and a removal that failed (the next boot will put the safety backup back — logged as such).
- [Low] `shows_login` extracted and asserted for `RestartNeeded`; the admission test waits 300 ms before asserting the drain is blocked; `Halt::of` comment; CLAUDE.md (the restore POST now takes an admission).

Raised by two layers, left to the project lead (Rule #25, blocks the merge until answered):
- [Medium] D-22-3-1: a rollback that worked, then a panic in the cache reloads, still shows "restore the safety backup by hand" — harmless (the library already holds it) but not the restart a new copy would ask for. Changing it needs new copy for the rolled-back case.

Dismissed:
- Maintenance briefly off between the panic and `mark_restart_needed` — the maintenance guard lives in the task outside the `catch_unwind` future; `mark_*` runs before it drops (checked by the edge-case layer).
- `RestoreAdmission` cloned by a layer / route without the layer — no layer clones extensions; without the layer there is no gate to hold.
- Restart text shown to every visitor — same as the stuck text: the maintenance page is one page for all.
- Key under `error.restore` — placement and apostrophe as approved; German "Sicherheitssicherung" is the approved wording.
- `arm_panic` twice for one file — no test does.

### Pass 2 — 2026-12-23 (same three layers)

No High. DE / IT lines checked again byte for byte: no finding.

Fixed:
- [Medium] A panic before the first change whose journal then could not be removed (or is unreadable) said "nothing was changed" while the next boot would roll back and drop the work entered since: it is now **stuck** with the safety backup named (maintenance on until a restart; restoring that backup by hand gives the state the library holds), so no work is entered in between. The safety name is recorded with the journal write.
- [Medium / Low] `finished` assumed the `restored` audit row was written: `audit` now returns whether it was; `finished` is set when it was, or when the journal is really gone — otherwise a later panic stays "stuck" (the boot will roll back, as the text says).
- [Low] Comments and AC 1 aligned with the order (audit row, `finished`, journal removal); "no journal of this restore" logged as `warn`, not as an error; a restore POST without its admission is logged (`warn`).

Dismissed / accepted:
- D-22-3-1 (rollback then panic) — with the project lead.
- The audit-row-then-panic window inside `audit` — the row is the last statement there; a panic after it and before the return is not reachable.
- Response-path layers after the handler released the admission — the restore holds maintenance from its drain to its end; only a stuck / restart state keeps it after, and those requests are the restore POST's own answer.
- Namespace, apostrophe, German wording, operator text for every visitor — as approved (pass 1).
- `RestartNeeded` names no file — the modal names the restored file just before (success line) only when no panic; logs carry the safety name on the stuck paths. Accepted.
- The admission test is time-based (300 ms) — accepted; the positive half (drain completes after the release) is deterministic.

### Pass 3 — 2026-12-23 (same three layers)

No High. DE / IT lines checked again: no finding.

Fixed:
- [Medium] The admission hand-off was only tested on a bare router, and a missing admission would have made every restore wait out the drain: `restore_run` now refuses at once (internal error, logged) without its `RestoreAdmission`, and `the_real_restore_route_receives_its_admission` posts through the real router (session, CSRF, route path) and gets the ordinary refusal, with no admission left behind.
- [Low] `journal_may_remain` (`symlink_metadata`, an error counts as "still there") replaces `exists()` where a journal's absence decides `finished` or "nothing was changed".
- [Low] AC 2 rewritten to match pass 2 (another restore's journal: `warn`, same answer; unreadable / not removed: stuck).

Dismissed / accepted:
- D-22-3-1 (rollback then panic) — with the project lead (re-raised by the blind layer).
- A successful restore whose audit row and journal removal both fail, without a panic, is undone by the next boot — the double failure #740 sends to the manual (D-22-3-2, story 22-11).
- Maintenance dropping during the unwind — the guard lives outside the `catch_unwind` future (confirmed in passes 1–2).
- The unreachable "journal stays, no safety name" fallback; another restore's journal treated as not ours; blocking file calls inline in `restore_core` (as before this story); the admission released before the role check (nothing there touches the database but the session already read); `arm_panic` leak on a failed assertion (the entry names that test's own file only); copy namespace and wording (approved).

### Pass 4 — 2026-12-23 (same three layers)

No High, no new Medium: the story is clean (Rule #6), apart from D-22-3-1, which waits for the project lead and blocks the merge (Rule #25). The Mediums the blind layer re-raised are D-22-3-1 and D-22-3-2. DE / IT lines: no finding.

Fixed (Low):
- The admission is released right before `restore_backup` (after the role check and the username read), so nothing of this POST reads the database outside it; a missing admission is refused after the role check (an anonymous request still gets the login redirect), without logging the URL's file name.

Accepted: the `/api/*` maintenance answer keeps "try again in a minute" while stuck or waiting for a restart (as stuck already did; agent-facing English, D8); the time-based half of the admission test; the reload hook placed before the reloads (a panic inside them reaches the same `catch_unwind`); `Halt` states not mutually enforced (each ends a restore; stuck wins).

## Project lead's answers (Rule #25) — 2026-12-23

- D-22-3-1: a rollback that worked, then a panic in the cache reloads, keeps the stuck text — approved (no new copy).
- D-22-3-3: no Playwright case for this story (Rule #3 exception) — approved.
