# Story hotfix-816: German and Italian are stored as a user's language

Status: review

GitHub issue: #816 (closes), P2. Outside any epic; ships in v1.31.2.

## Story

As a user reading mybibli in German or Italian, I want my choice kept with my account, so that it follows me to another browser and is not replaced by an older one at each login.

## Acceptance Criteria

1. The four languages are stored by the language selector and restored at login.
2. One shared list of languages (`i18n::SUPPORTED_LOCALES`); the column accepts exactly these.
3. Stored rows are unchanged by the migration.

## Notes

- One migration: `ALTER TABLE users MODIFY preferred_language` (two values appended to the ENUM).
- A user who chose DE or IT before the update still has the older FR / EN (or nothing) stored: they choose once more after the update (when the selector already shows DE or IT: another language, then back, as choosing the language in use stores nothing). mybibli cannot know the lost choice.
- No new copy.

## Checklist (Rule #25)

No secret; no clock; (c) no threshold; (d) no new control; (e) no record named.

## Review

**Pass 1 (2026-12-26): 0 High, 1 Medium, 3 Low, all fixed.** M1: the E2E stored German on the shared librarian while other specs ran; it now creates its own user. Lows: `tag_to_locale` reads the shared list, note above, comments.
