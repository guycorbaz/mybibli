# Story 22.3: Restore edge cases (closes #740)

Status: review

## Story

As the person running the library,
I want a restore that worked to never tell me to undo it,
So that following the message never loses work.

Epic 22, decision D5. Code: `src/services/backup/restore/mod.rs`, `src/services/maintenance.rs`, `src/middleware/maintenance.rs`, `src/routes/admin_backups_restore.rs`. Independent of 22-2 (disjoint files, Rule #24); 22-4 follows.

## Acceptance Criteria

1. **Finished flag (item 1).** `Progress` carries `finished`, set right after a successful restore wrote its audit row and removed its journal. A panic after it (the cache reloads) answers `RestoreOutcome::RestartNeeded`: maintenance stays on until a restart (`Maintenance::mark_restart_needed`, backup guard kept like a stuck restore), the modal and every page show `error.restore.restart_needed` (approved copy), no "Log in again" link. Never the "restore the safety backup by hand" text.
2. **Journal written, nothing changed (item 2).** `Progress` records the journal write; a panic between it and the first change (`mark_changed`) removes the journal **when it carries this `restore_id`** (an unreadable journal or another restore's is left, logged `error`), then answers "nothing was changed" as before; maintenance ends, the guard is free.
3. **Restore POST admitted (item 3).** The maintenance layer gives the restore POST an `Admission` like any request (refused with the maintenance answer while active), carried to the handler in a `RestoreAdmission` request extension; `restore_run` releases it first thing, before the restore drains. Session resolution and CSRF of that POST never run during a load.
4. **Tests.** A debug-only hook (`PANIC_AT`: file name + `PanicPoint::{AfterJournal, AfterFirstChange, InCacheReload}`) injects a panic at each point; integration tests assert outcome, journal and maintenance / guard state for each; the admission test shows a drain waits for the admitted POST until its handler releases it; the restart text is asserted on a page; `tests/backup_restore.rs` and `tests/backup_restore_maintenance.rs` stay green; locale parity.

## Decisions

- D-22-3-1: only a **restored** outcome sets `finished`. A rollback that worked and then panics in the reloads keeps the existing stuck text ("restore the safety backup by hand"): following it restores the state the library already holds, so it loses nothing; the approved copy says "The backup was restored", which would be false there. Noted for the project lead.
- D-22-3-2: the double failure (audit row and journal removal both failing) and the reverse-proxy 504 named in #740 are manual topics (story 22-11), not code.

## Dev Agent Record

- `Progress` gains `finished` and `journal_written`; `panicked_outcome` is async (reads / removes the journal in `spawn_blocking`) and checks `finished` first.
- `Maintenance` gains `restart_needed` (+ `mark_restart_needed`, `halted()` used by the drain-timeout and guard-drop paths); `middleware::maintenance::Halt { Stuck(safety), RestartNeeded }` picks the text (`maintenance_text(Option<&Halt>, loc)`).
- The test hook `PANIC_AFTER_FIRST_CHANGE` became `PANIC_AT` with a `PanicPoint`.
- Locale key `error.restore.restart_needed` in en / fr / de / it, approved text.
- Tests: `a_panic_before_the_first_change_removes_its_journal`, `a_panic_after_the_restore_finished_asks_for_a_restart` (`tests/backup_restore.rs`); `a_restart_needed_restore_says_restart_not_restore`, `the_restore_post_is_admitted_until_its_handler_releases_it` (`tests/backup_restore_maintenance.rs`); the maintenance-text unit test covers the restart text.
