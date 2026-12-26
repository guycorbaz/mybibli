# Story 23.2: Every text in the reader's language (closes #818, #800)

Status: in-progress

## Story

As a reader,
I want no message in another language than mine,
So that I understand every page.

Epic 23, decisions D17 and D19 (copy approved 2026-12-26, `admin.trash.restore_conflict_contributor` included).

## Acceptance Criteria

1. The locale middleware runs each request inside `i18n::with_locale`; the 64 `t!()` calls that named no locale read `i18n::current_locale()`. Outside a request: English (logs only). `/api/*`: English, as the agent-facing texts already are.
2. `AppError` answers in the request's language. An identifier (`NotFound("volume_state")`, `Conflict("username_taken")`) that reaches the answer is replaced by a text; the log keeps it. `error.version_mismatch` / `error.soft_deleted`, which inserted a technical name, become `error.record_changed` / `error.record_deleted`.
3. The places #818 lists are translated: volume page and edit form, "Accept?", the location's status icons, the navigation's names, the wish list print page (`<html lang>`), the inline edit buttons, two dismiss buttons, the re-download without a code, the restore conflict line.
4. `APP_LANGUAGE` is no longer read (ignored when still set); it leaves the compose files and `.env.example`. The manual follows in 23.13.
5. Audits: `every_t_call_names_its_locale`, `no_literal_word_in_template_text` (attributes included; allow-list of names and key caps).
6. E2E: `reader-language.spec.ts` reads in German a volume page, its form, a contributor refusal, the inline edit buttons and the answer about a genre that is gone.

## Dev Agent Record

- A task-local, not `rust_i18n::set_locale`, which is process-wide. A spawned task does not inherit it: it is given the locale, as before.
