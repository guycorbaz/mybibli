# Story hotfix-setup-access: an unfinished wizard answers only the administrator

Status: review

Security fix, P1. Private advisory GHSA-h9qw-987m-qwfq (draft until the release); no public issue (`SECURITY.md`). Ships in v1.31.2. **Not pushed before the release is ready.**

## Decision (project lead, 2026-12-26)

- **D1** As soon as an active administrator exists, `/setup*` accepts only a signed-in administrator. Anonymous: login page, back to the wizard afterwards. Librarian: the usual 403. A fresh install is unchanged, since Step 1 signs the administrator in.

## Acceptance Criteria

1. With an administrator and an uncompleted wizard, the page and the four posts write nothing for an anonymous visitor or a librarian.
2. The administrator resumes the wizard and completes it.
3. A fresh install goes through the wizard as before.
4. A browser that loses the race of Step 1 never rewrites the account just created.

## Interleavings (Rule #22)

| Case | Expected |
|---|---|
| Two Step 1 posts, the second read "no administrator" at its entry check, the first commits before its account lookup | second check before the update path: login page, account untouched |
| Same, the first commits after the lookup | insert path: it waits for the first creation (primary-key lock on the `setup_completed_at` row), then refuses: `admin_already_created` or `username_taken` |
| Step 1 stops between its INSERT and the gate refresh | the next wizard page recomputes the gate; `/login` answers |
| Step 2, 3 or complete posted before any administrator exists | login page, then Step 1; nothing written |

The first window cannot be forced from a test without a hook; the other three each have their test.

## Statement -> proof

| Statement | Proof |
|---|---|
| only an administrator can go on (manual ch. 1, threat model 5.14, route matrix) | `resolve_active_step`; `an_unfinished_wizard_answers_only_the_administrator` (fails without the check); wizard E2E |

## Checklist (Rule #25)

(a) no secret written; (b) no clock; (c) a completed wizard is unaffected (404); (d) no new control; (e) no record named.

## Senior Developer Review (AI)

**Pass 1 (2026-12-26): 0 High, 1 Medium, 4 Low.** The hole is closed. Fixed: M1 (a stale gate cache and the new check could bounce between `/login` and `/setup` until a restart), L1 (steps 2, 3 and complete open to a visitor before the first administrator, older), L2 (two administrators from two simultaneous Step 1 posts, older), L3 (comments), L4 (manual chapters 1 and 7, threat model). The `CLAUDE.md` wizard paragraph is left to the project lead.

**Pass 2 (2026-12-26): 0 High, 0 Medium, 3 Low.** Fixed: R1 (manual chapter 7 offered `MYBIBLI_RESET_ADMIN`, which refuses when no administrator is active), R2 (route matrix, threat model wording), R3 (comments). Text only; no further pass needed.
