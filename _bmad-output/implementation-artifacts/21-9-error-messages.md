# Story 21.9: Error messages that say what to do (closes #759, #555)

Status: done

## Story

As a librarian,
I want every error to say what happened, why, and what I can do,
so that I am never left with a dead end.

## Context

Epic 21 (`_bmad-output/planning-artifacts/epics.md`, Story 21.9), decisions D14 and D17 (approved by the project lead, 2026-12-05). Foundation Rule #9; `docs/error-message-style.md`.

## Decisions

- **D17 — approved copy (EN / FR), DE and IT translated here:** `contributor.error.name_taken`, `error.restore.gone`, `error.restore.not_a_backup`, `proposals.error_accept_kind` (texts in the epic; DE / IT below).
- **D14 — `proposals.edit_error_*` capitalisation.** Approved as "capital first letter, no full stop". Found while developing: the eleven lower-case hints are never shown alone — `ProposalEdit` composes them as `proposals.edit_field_hint` = "%{field}: %{hint}" / « %{field} : %{hint} » ("Subtitle: a value is required", « Sous-titre : une valeur est obligatoire »), while the capitalised ones are shown alone. A capital after the colon is wrong in French typography. **Replaced by the project lead (2026-12-05):** no capital after the field's name. The texts stay as they are; `docs/error-message-style.md` states the rule (a hint shown alone: capital, no full stop; a hint after the field's name: lower case).
- **Two-part messages (#555 item 2):** `expected_tome.conflict` stays a pair with its `conflict_*` sentence; `docs/error-message-style.md` gains the rule.

DE / IT drafts (review in the PR):
- `contributor.error.name_taken`: DE "Es wurde nichts gespeichert: Ein anderer Mitwirkender trägt bereits diesen Namen. Wählen Sie einen anderen Namen oder verwenden Sie stattdessen den vorhandenen Mitwirkenden." · IT "Non è stato salvato nulla: un altro collaboratore ha già questo nome. Scegli un altro nome, oppure usa il collaboratore esistente."
- `error.restore.gone`: DE "… Laden Sie die Liste neu und wählen Sie dann eine andere Sicherung." · IT "… Ricarica l'elenco, poi scegli un altro backup."
- `error.restore.not_a_backup`: DE "Diese Datei kann nicht wiederhergestellt werden: Ihr Name oder ihr Inhalt entspricht keiner Sicherung, die diese mybibli-Version lesen kann. Es wurde nichts geändert. Wählen Sie eine andere Sicherung aus der Liste." · IT "Questo file non può essere ripristinato: il suo nome o il suo contenuto non è quello di un backup che questa versione di mybibli sa leggere. Non è stato modificato nulla. Scegli un altro backup dall'elenco."
- `proposals.error_accept_kind`: DE "Dieser Vorschlag kann auf dieser Seite nicht angenommen werden. Es wurde nichts geändert; laden Sie die Seite neu und versuchen Sie es erneut." · IT "Questa proposta non può essere accettata da questa pagina. Non è stato modificato nulla; ricarica la pagina e riprova."

## Acceptance Criteria

1. The keys read as approved in the four locales; `locale_parity` passes.
2. `docs/error-message-style.md` describes two-part messages.
3. The tests pinning the reworded copy are updated (`tests/contributor_live_name.rs`, `contributor-live-name.spec.ts`).
4. D14 as replaced: the rule is in the style guide; no `proposals.edit_error_*` text changes.

## Dev Agent Record

### Agent Model Used

Claude Opus 5.5 (claude-opus-5-5)

### Completion Notes List

- Four keys reworded in the four locales (D17); the two tests pinning `contributor.error.name_taken` updated (Rust route + service test, E2E regex now matches the sentence's middle in both languages).
- D14 replaced by the project lead (2026-12-05): no capital after the field's name; rule added to `docs/error-message-style.md`, no `edit_error_*` text changed. The rule for two-part messages added as well (#555 item 2).
- Gates: `locale_parity::`, `contributor_live_name::` (16 passed), `backup_restore::` DB tests green; unit tests of `backup::restore` and `proposal_accept` green; `npx tsc --noEmit` OK. Copy-only story: no separate review pass; the DE / IT drafts are reviewed in the PR.

### File List

- `locales/{en,fr,de,it}.yml`, `docs/error-message-style.md`, `tests/contributor_live_name.rs`, `tests/e2e/specs/journeys/contributor-live-name.spec.ts`
