# Story 23.2: Every text in the reader's language (closes #818, #800)

Status: done

## Story

As a reader,
I want no message in another language than mine,
So that I understand every page.

Epic 23, decisions D17 and D19 (copy approved 2026-12-26, `admin.trash.restore_conflict_contributor` included).

## Acceptance Criteria

1. The locale middleware runs each request inside `i18n::with_locale`; the 64 `t!()` calls that named no locale read `i18n::current_locale()`. Outside a request: English. The layers that answer before the locale layer (maintenance, session) resolve the language themselves. `/api/*`: English, as the agent-facing texts already are.
2. `AppError` answers in the request's language. An identifier (`NotFound("volume_state")`, `Conflict("username_taken")`) that reaches the answer is replaced by a text; the log keeps it. `error.version_mismatch` / `error.soft_deleted`, which inserted a technical name, become `error.record_changed` / `error.record_deleted`.
3. The places #818 lists are translated: volume page and edit form, "Accept?", the location's status icons, the navigation's names, the wish list print page (`<html lang>`), the inline edit buttons, every dismiss button (server-built ones too), the re-download without a code, the two restore conflict lines (series, contributor).
4. `APP_LANGUAGE` is no longer read (ignored when still set); it leaves the compose files and `.env.example`. The manual follows in 23.13.
5. Audits: `every_t_call_names_its_locale`, `no_literal_word_in_template_text` (attributes included; allow-list of names and key caps).
6. E2E: `reader-language.spec.ts` reads in German a volume page, its form, a contributor refusal, the inline edit buttons and the answer about a genre that is gone.

## Dev Agent Record

- A task-local, not `rust_i18n::set_locale`, which is process-wide. A spawned task does not inherit it: it is given the locale, as before.

## Visible decisions

| Text | State |
|---|---|
| Copy of 23.2 in `epics.md`, `admin.trash.restore_conflict_contributor` | approved 2026-12-26 |
| `admin.trash.restore_conflict_series` | approved 2026-12-26 |
| `cover_upload.error.too_large`, `cover_upload.error.invalid_image` (completed) | approved 2026-12-26 |

## Senior Developer Review (AI)

### Pass 1 — 2026-12-26

- [Medium] The restore conflict line of a series was still in English → `restore_conflict_series`.
- [Medium] `every_t_call_names_its_locale` missed part of `utils.rs`, `csrf.rs`, `maintenance.rs`, `routes/mod.rs` (a `/*` inside a path, an early test module) → reads `production_rust_sources`, and a comment opens only after a blank; the older key audit has the same fix.
- [Medium] The cover upload showed the decoder's English words → localized texts, the detail in the log. Found with it: axum stopped an upload at 2 MiB while the page announces 10 → limit set on the route, E2E case with 3 MiB.
- [Medium] The server-built dismiss button said "Dismiss" to everyone → request locale; its audit allow-list is empty.
- [Low] Session-layer error page in the reader's language; a leaked conflict identifier no longer says "changed" unless it is a version mismatch; media type refusal localized; middleware test of the scope; stale comments.
- Accepted: the template audit does not read literals inside Askama expressions nor attributes other than the four named ones (none today); French "Étiquette:" without a space, as the other rows of that page.

### Pass 2 — 2026-12-26

No High, no Medium.

- [Low] The maintenance answer's dismiss button in the reader's language; `invalid_image` says what to do; German wording of `too_large`; a stale comment; Rust tests of the upload answers (`tests/title_cover_upload.rs`).
- Found outside the story and fixed here: an accepted upload answered 303, which the browser follows by itself, so the page kept the old cover until a reload → 200 + `HX-Redirect`.

### Local gates — 2026-12-26

clippy clean; Rust 2 157 + 1 169 passed; E2E 562 passed, 2 skipped, 0 flaky.
