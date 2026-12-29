# Contributing to mybibli

Thank you for looking. Before anything else, the honest framing:

**mybibli is a personal project.** It was written by one person to catalog one
household's library, and it is published under AGPL-3.0-or-later because software like
this is more useful shared than hoarded — not because it is seeking a team. There is no
roadmap commitment, no support obligation, and no service-level agreement. Issues may
sit for weeks. A pull request may be declined for reasons of taste.

None of that is a reason to stay away. It is a reason to talk before you build.

## The most useful things you can do

**In rough order of usefulness to this project:**

1. **Tell us it broke.** A bug report with a version number and a way to reproduce is worth more than a patch that guesses. → [Bug Report](https://github.com/guycorbaz/mybibli/issues/new?template=bug_report.yml)
2. **Report a security defect — privately.** See [SECURITY.md](SECURITY.md). Never in a public issue.
3. **Tell us what you catalog.** mybibli was shaped by one collection. Media types, series conventions, and cataloging habits it has never met are genuinely interesting. → [Change Request](https://github.com/guycorbaz/mybibli/issues/new?template=change_request.yml)
4. **Improve the translations.** The UI is in French, English, German and Italian (`locales/*.yml`). Wrong, awkward, or missing strings are easy to fix and immediately visible — German and Italian especially welcome a native reader.
5. **Send code** — after an issue exists and has been discussed.

Questions that are not defects belong in
[Discussions](https://github.com/guycorbaz/mybibli/discussions), not in the issue
tracker.

## Filing an issue

Blank issues are disabled on purpose. Four templates cover what this tracker holds:

| Template | For |
| --- | --- |
| 🐛 **Bug Report** | a defect or regression in the app |
| 🔀 **Change Request** | a change to requirements, architecture, or implementation |
| ⚠️ **Known Failure** | a known, non-blocking quirk being recorded as accepted |
| 🔍 **Code Review Finding** | a deferred finding from an adversarial review (internal use) |

For a bug, always include the **version** — it is printed in the log at startup, along
with the build commit — and say whether you run the Docker image or a source build.

## Before you write code

**Open an issue first, and wait for a reply.** This is not bureaucracy; it is the
cheapest way to avoid throwing your evening away. A change that conflicts with the
architecture, or that expands the product beyond a single household, will be declined —
and it is much better to learn that in a paragraph than in a diff.

Two shapes of contribution are declined by default, so that you do not discover it late:

- **Multi-tenancy.** mybibli is single-tenant by construction: one household, one catalog, admins trusted with everything. See `CLAUDE.md` § Single-tenant.
- **A frontend framework.** Server-rendered Askama templates plus HTMX, with a strict CSP and zero inline scripts or styles, is a design decision and not an accident.

## Development setup

The short version first; the full developer reference follows.

```bash
# Prerequisites: Docker + Compose, rustup (the Rust version is pinned in
# rust-toolchain.toml and installed on first use), Node.js 24

# Full stack — app, MariaDB, mock metadata providers
cd tests/e2e && docker compose -f docker-compose.test.yml up --build
# The app listens on http://localhost:8080
```

Checks, in the order CI runs them:

```bash
cargo check                          # fast type-check
cargo clippy -- -D warnings          # zero-warnings policy — CI fails on any warning
SQLX_OFFLINE=true cargo test --lib   # ~1,900 unit tests, a few seconds
cargo sqlx prepare --check --workspace -- --all-targets   # offline query cache in sync
```

Database integration tests and the two Playwright E2E lanes are described below.

## Developer reference

### Seeded users

The development and test stacks set `MYBIBLI_SEED_DEV_USERS=1`, which keeps two seeded
accounts: `admin` / `admin` and `librarian` / `librarian`. Without that variable — every
production install — the seed gate deletes them at boot and the first-launch wizard at
`/setup` creates the admin. Never set it in production. `MYBIBLI_SKIP_SETUP=1` bypasses
the wizard (strict accept-set: `1` / `true` / `TRUE`).

### Build and check

```bash
cargo check                          # fast type-check
cargo build                          # full debug build
cargo clippy -- -D warnings          # zero-warnings policy
```

### Database integration tests

Every `tests/*.rs` file is a module of one test binary, `tests/integration.rs`; a new file
is declared there. Each test gets a fresh database.

```bash
docker compose -f tests/docker-compose.rust-test.yml up -d
SQLX_OFFLINE=true \
DATABASE_URL='mysql://root:root_test@localhost:3307/mybibli_rust_test' \
cargo test --test integration                       # all of them
# one file, by module name: append  -- find_similar::
```

### E2E tests

The Playwright suite has two CI lanes:

```bash
cd tests/e2e

# Lane 1 — seeded stack (most specs), MYBIBLI_SKIP_SETUP=1 baked in
docker compose -f docker-compose.test.yml up --build -d
npm test

# Lane 2 — first-launch wizard, on a fresh database
docker compose -f docker-compose.test.yml -f docker-compose.wizard.yml up -d --build --wait
docker compose -f docker-compose.test.yml -f docker-compose.wizard.yml exec -T db \
    mariadb -uroot -proot_test mybibli_test -e "DELETE FROM sessions; DELETE FROM users;"
docker compose -f docker-compose.test.yml -f docker-compose.wizard.yml restart mybibli
MYBIBLI_SETUP_E2E=1 npx playwright test specs/journeys/setup-wizard.spec.ts

# One spec
npx playwright test specs/journeys/<spec>.spec.ts
```

No `waitForTimeout(...)`: a CI gate refuses it — wait on DOM state instead.
`./scripts/e2e-reset.sh` tears the E2E stack down, rebuilds it and waits until it is
ready, when local data from earlier runs gets in the way.

### Database migrations

Migrations live in `migrations/`. The SQLx offline cache in `.sqlx/` is committed and must
stay in sync:

```bash
cargo sqlx prepare                   # after any query change (database named mybibli_rust_test, migrated)
cargo sqlx prepare --check --workspace -- --all-targets
```

### Translations

`locales/{en,fr,de,it}.yml` — a key must exist in all four, with the same `%{...}`
placeholders as the English one; `locale_parity` fails the build otherwise. After adding
or renaming keys:

```bash
touch src/lib.rs && cargo build      # the rust-i18n macro re-reads the files
```

### Reference documents

- [`docs/ci-cd.md`](docs/ci-cd.md) — the CI gates, Docker Hub publishing, the release procedure.
- [`docs/auth-threat-model.md`](docs/auth-threat-model.md) — the auth surface and its accepted posture; read it before touching CSRF, cookies or sessions.
- [`docs/route-role-matrix.md`](docs/route-role-matrix.md) — every route with its role gate and CSRF status.
- [`docs/permanent-delete-and-purge.md`](docs/permanent-delete-and-purge.md) — soft delete, Trash, the auto-purge.
- [`docs/error-message-style.md`](docs/error-message-style.md) — how every error message is written.
- [`docs/unimarc-mapping.md`](docs/unimarc-mapping.md) — the UNIMARC-aligned cataloguing fields.
- [`docs/accessibility-audit.md`](docs/accessibility-audit.md) — the WCAG 2.2 AA audit.
- Product and planning, under `_bmad-output/`: the [product brief](_bmad-output/planning-artifacts/product-brief-mybibli.md), [PRD](_bmad-output/planning-artifacts/prd.md), [architecture](_bmad-output/planning-artifacts/architecture.md), [UX specification](_bmad-output/planning-artifacts/ux-design-specification.md), [epics](_bmad-output/planning-artifacts/epics.md), the [sprint status](_bmad-output/implementation-artifacts/sprint-status.yaml) and one retrospective per epic.

`CLAUDE.md` at the repository root carries the coding standards, the architecture
overview, and the app's known quirks. It is long, and it is the file to read before
touching anything structural.

## House rules for a patch

- **English everywhere in the source** — code, comments, commit messages, test names. The *user interface* speaks four languages; the repository is English only.
- **No hard-coded user-facing strings.** Every label goes through `rust-i18n`, with the French, English, German and Italian translations supplied (`tests/locale_parity.rs` fails the build on a missing key). A patch that adds an English string only is incomplete.
- **No inline scripts or styles.** The CSP is `script-src 'self'` / `style-src 'self'` with no `unsafe-inline` and no `unsafe-eval`. Behaviour goes in `static/js/`, styling in Tailwind classes.
- **Run `cargo sqlx prepare` after any query change** and commit the resulting `.sqlx/`.
- **Tests come with the change.** A bug fix carries the test that fails without it. A feature carries unit tests, and an E2E spec if it has a reachable surface.
- **Accessibility is gated in CI.** An axe-core job covers every reachable page; WCAG 2.2 AA is the target, not a stretch goal.
- **Keep `sprint-status.yaml` out of your PR.** That file is the internal source of truth for the development plan and is only edited by the story that transits.

## Pull requests

Work from a fork, on a branch off `main`. (The `story/N-M-slug` convention you will see
in the history is the maintainer's internal workflow; you are not expected to follow
it.)

Commit messages follow the repository's existing form — a type, the issue number, and a
sentence in the imperative:

```
fix(#470): serialise the language-toggle describe, and fix what that exposed
feat(#443): apply labels to titles and volumes
```

Before you open the PR:

- [ ] `cargo clippy -- -D warnings` is clean
- [ ] `SQLX_OFFLINE=true cargo test --lib` passes
- [ ] `.sqlx/` is regenerated if you touched a query
- [ ] `en`, `fr`, `de` and `it` translations exist for any new string (`cargo test --test locale_parity`)
- [ ] the PR body names the issue it closes and says what you tested

CI must be green before a merge, and it is not bypassed. Expect review comments — the
codebase has strong conventions and they are enforced kindly but consistently.

## Licensing of contributions

mybibli is licensed **AGPL-3.0-or-later**. By submitting a pull request you agree that
your contribution is licensed under the same terms. There is no CLA and no copyright
assignment: your commits stay yours in the history.

Note what the AGPL asks of *operators*, not just of distributors: if you run a modified
version and let other people use it over a network, they are entitled to your source.

## Conduct

Everyone taking part is expected to follow the
[Code of Conduct](CODE_OF_CONDUCT.md).
