# Story 23.10: No error without a word (#796, #802, #805)

Status: in-progress

## Story

As a librarian,
I want to be told when the session or the connection is lost,
so that I do not retry blindly.

Acceptance criteria: `epics.md`, story 23.10. Decision: D18. The three texts were approved with the epic.

## Design

- **Expired session (#796).** The series, contributor and borrower fields share `static/js/search-session.js`. The lookup does not follow the redirect to the login page (following it opened a new anonymous session). The field says so under its list, once, with a link to `/login?next=<this page and its query>`. The next search that gets an answer removes the line. Focus never moves.
- **No answer (#805).** `genericErrorText` without a status reads `error.no_answer`.
- **Closed modal (#802).** htmx sends its events to the Confirm button, which left the page with the modal, so nothing reached `body`. `mybibli.js::initClosedModalErrors` watches the request itself, for both modal slots: Confirm no longer in the page when the answer arrives + failure = one entry in `#feedback-list`. The CSRF refusal is left to `csrf.js`, which already shows it. The dead "Path B" of `modal.js` is gone.
- **Flag.** In `modal.js` and `inline-form.js` it now holds the request and is dropped when that request ends.

| # | State | Expected | Test |
|---|---|---|---|
| S1 | Confirm, Escape, then a refusal | The server's entry, once, in the page | `locations.spec.ts` "an error answering after the modal was closed…" |
| S2 | The same with a proxy's page / no answer | The generic line / the "no answer" text | same |
| S3 | A failed Confirm, then the modal again | It opens, confirms and closes as usual | same |
| S4 | Session expired while typing in each of the three fields | The line under the field, back to the page after login | `series-combobox.spec.ts` |
| S5 | Logged in again from another tab | The next search removes the line | same |

A search field whose request gets no answer at all stays silent as before: `error.no_answer` speaks of a change to save, and the "connection lost" screen covers a lost network.
