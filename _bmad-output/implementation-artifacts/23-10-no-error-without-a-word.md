# Story 23.10: No error without a word (#796, #802, #805)

Status: done

## Story

As a librarian,
I want to be told when the session or the connection is lost,
so that I do not retry blindly.

Acceptance criteria: `epics.md`, story 23.10. Decision: D18. The three texts were approved with the epic.

## Design

- **Expired session (#796).** The series, contributor and borrower fields share `static/js/search-session.js`. The lookup does not follow the redirect to the login page (following it opened a new anonymous session). The field says so under its list, once, with a link to `/login?next=<this page and its query>`. The next search that gets an answer removes the line. Focus never moves.
- **No answer (#805).** `genericErrorText` without a status reads `error.no_answer`.
- **Closed modal (#802).** htmx sends its events to the Confirm button, which left the page with the modal, so nothing reached `body`. `mybibli.js::initClosedModalErrors` watches the request itself, for both modal slots: Confirm no longer in the page when the answer arrives + failure = one entry in `#feedback-list`. The CSRF refusal is shown the same way: htmx cannot find its target from a button that left the page. The dead "Path B" of `modal.js` is gone.
- **Flag.** In `modal.js` and `inline-form.js` it now holds the request, is dropped when that request ends, and `modal-close` closes only the modal that request came from.

| # | State | Expected | Test |
|---|---|---|---|
| S1 | Confirm, Escape, then a refusal | The server's entry, once, in the page | `locations.spec.ts` "an error answering after the modal was closed…" |
| S2 | The same with a proxy's page / no answer | The generic line / the "no answer" text | same |
| S3 | A failed Confirm, then the modal again | It opens, confirms and closes as usual | same |
| S3b | Confirm, Escape, another modal opened, then the first succeeds | The second modal stays open | `locations.spec.ts` "a late success…" |
| S3c | Session expired, Confirm, Escape, then the CSRF refusal | "Session expired", once, in the page | `locations.spec.ts` "a session expired at the Confirm…" |
| S3e | Session expired, Confirm, modal left open | The modal closes, "Session expired" once in the page | both specs |
| S3d | S1 in the admin modal slot | The same | `admin-modal-lifecycle.spec.ts` |
| S4 | Session expired while typing in each of the three fields | The line under the field, back to the page after login | `series-combobox.spec.ts` |
| S5 | Logged in again from another tab | The next search removes the line | same |

A search field whose request gets no answer at all stays silent as before: `error.no_answer` speaks of a change to save, and the "connection lost" screen covers a lost network.

### Local gates — 2026-12-27

Clippy 0. Rust: 2168 unit and 1194 integration tests passed. Browser suite: 571 passed, 2 skipped.

## Senior Developer Review (AI)

### Pass 1 — 2026-12-27

One Medium, four Low, all fixed: the CSRF refusal of a closed modal was still shown nowhere; the late success of a closed modal could close the next one; three missing tests (S3b, S3c, S3d); a late answer could remove or show the session line; the line is now part of the field's description. German and Italian lines checked.

### Pass 2 — 2026-12-27

One Medium, older than the story, fixed: with the modal left open, the refusal of an expired session closed it without a word (S3e, both slots). Low: a comment. Kept: in the admin slot, the late success of a delete still empties the slot out of band, so it can close the confirmation opened meanwhile; nothing typed is lost there. 

### Pass 3 — 2026-12-27

The last fix read again: no finding.
