<p align="center">
  <img src="https://raw.githubusercontent.com/guycorbaz/mybibli/main/docs/mybibli-logo/png/mybibli-logo-800w.png" alt="mybibli" width="440">
</p>

# mybibli

> **Self-hosted personal library catalog** — Rust + Axum + MariaDB. Single-tenant, single household, runs on your NAS.

[![GitHub](https://img.shields.io/badge/source-github.com%2Fguycorbaz%2Fmybibli-blue?logo=github)](https://github.com/guycorbaz/mybibli) · [![Roadmap](https://img.shields.io/badge/roadmap-guycorbaz.github.io%2Fmybibli-purple)](https://guycorbaz.github.io/mybibli/roadmap.html) · [![License: AGPL v3+](https://img.shields.io/badge/license-AGPL--3.0%20or%20later-orange)](https://github.com/guycorbaz/mybibli/blob/main/LICENSE)

## 🛑 Install 1.1.0 or later — required

Tags below `1.1.0` (`v1.0.0` … `v1.0.5`) shipped with a hard-coded `admin/admin` seed. **Anyone reaching that container's URL gained admin.** Every pre-1.1.0 tag has been removed from Docker Hub to prevent accidental installs. Fresh installs at 1.1.0+ greet you with the first-launch setup wizard (you create the admin account, the seed is gated out).

If you ran a pre-1.1.0 build, wipe the database before pulling 1.1.0+. See [the install warning](https://github.com/guycorbaz/mybibli#-do-not-install-versions-below-110) for the full writeup.

## ⚠️ Built for a local network, not for the open internet

mybibli is designed for one household on one LAN. Repeated login failures are slowed down but never blocked, there is no second authentication factor, the session cookie carries no `Secure` attribute unless you set `MYBIBLI_COOKIE_SECURE=true`, and the catalogue is readable without signing in — a feature, not an oversight.

**Do not forward a port to it.** To reach your library from outside the house, use a private tunnel (Tailscale, WireGuard, your router's VPN), or put it behind a TLS reverse proxy **and** set `MYBIBLI_COOKIE_SECURE=true`. The reasoning is in [`docs/auth-threat-model.md`](https://github.com/guycorbaz/mybibli/blob/main/docs/auth-threat-model.md); report anything that contradicts it via [`SECURITY.md`](https://github.com/guycorbaz/mybibli/blob/main/SECURITY.md).

## What it is

- **Barcode-first cataloging.** Scan ISBN / EAN-13 → metadata resolves asynchronously through a chain of eight sources (BnF → Google Books → Library of Congress → Open Library → MusicBrainz → OMDb → TMDb, plus K10plus completing bibliographic zones) with cover-image download and similar-title detection.
- **Multi-media.** Books, BD/comics with multi-position omnibus volumes, audio, films/series — each typed correctly with the right provider chosen automatically.
- **Series + collection awareness.** A title joins a series from its own page through a search field that also creates a missing series (v1.31.0+); gap detection on series volumes, *expected tomes* naming the missing ones (one click to the wish list, filled automatically when you scan the book), Dewey-based browsing, similar-titles section.
- **AI agents, under supervision (MCP).** A built-in MCP server at `/api/mcp`: an AI agent with a *propose* API key reads the catalog and proposes series, missing tomes, metadata and covers, citing its sources. It never changes the catalog — a librarian accepts, edits or rejects each proposal on the Proposals page (merging two duplicates is an administrator's decision). For the LAN only: set `MYBIBLI_MCP_ALLOWED_HOSTS` to the name or IP the agent calls the NAS by (then recreate the container with `docker compose up -d` — a plain restart keeps the old environment). Proposals can be reviewed in any order, and the agent is told which sources mybibli already queried (v1.22.0); since v1.23.0 it can flag a doubtful title or copy with a management label, for the librarian to confirm; since v1.25.0 it has 18 tools, follows *skills* — Markdown instructions an admin writes in **Admin → Skills**, served as MCP prompts — and can propose a series correction (name, open / closed, total, expected tomes to remove) or a volume's current value; since v1.26.0 it can send a cover as a file and propose a purchase price alone; since v1.27.0 four default skills about comics ship inactive, as models an admin may activate or edit; since v1.32.0 it has 20 tools, and can also propose the media type, genre, language, ISBN and page count of a title, a wrong field to empty, a contributor to remove or whose role changes, and a merge of two duplicates. On its first afternoon on a real household library, an agent suggested 352 improvements; the librarian kept 245, and 190 books came out better described — most of them titles the usual catalogs had no record of.
- **Scanning with a camera** (v1.33.0+). A *Camera* button next to each scan field reads barcodes with a phone or a webcam, next to the USB scanner. Browsers only allow it over HTTPS (or `localhost`).
- **Merging duplicates** (v1.32.0+). Two titles, or two entries of the same contributor, side by side with a choice for each value that differs; volumes, loans, labels and series follow, and the name of a merged contributor can be remembered for the next scans. Administrators only, and final: back up first.
- **Management labels.** An admin defines a vocabulary once ("To check", "Re-read", "Damaged binding"); a librarian applies any of it to titles *and* to individual copies from that one shared list, and a `/labels` page lists the vocabulary with its counts and drills down to what carries each label. Internal to the library — an anonymous visitor sees none of it.
- **Storage-location tracking.** Configurable hierarchy (room → shelf → row → …), barcode-on-shelf workflow, per-location volume list, optional organizational containers (folders, not shelves), shelf-audit workflow ("À contrôler") with home-dashboard indicator.
- **Loan management.** Borrower CRUD, loan registration with automatic location restoration on return, overdue threshold (admin-configurable), per-borrower history.
- **Wishlist + valuation.** First-class `/wishlist` with provider-chain ISBN preview + free-form add, mark-as-bought, server-rendered PDF export. Optional per-volume `purchase_price` + `current_value` with per-currency totals and a `/stats/value` page that opens with the coverage of the estimates — overall, per genre, per series (default OFF, admin opt-in).
- **JSON HTTP API.** `/api/v1/*` with API-key auth (argon2-hashed, `Authorization: Bearer` or `X-API-Key`), read-only and read-write scopes (plus the *propose* scope for AI agents, above). Mint / revoke / hard-delete keys from `/admin?tab=api_keys`. CSRF short-circuits on `/api/*` because bearer auth doesn't ride on cookies.
- **Multi-role auth.** Anonymous (read-only) · Librarian (catalog + loans) · Admin (everything). Session inactivity timeout with keep-alive toast. **Four UI languages** — English, French, German, Italian — with per-user preference toggle.
- **Hardened by construction.** Strict CSP (no `unsafe-inline`/`unsafe-eval`), CSRF synchronizer-token middleware on every state-changing request with server-rendered "session expired" feedback, scanner-guard against burst-keyboard input leaking into modals.
- **Admin panel.** Health dashboard (entity counts, MariaDB version, disk usage, provider reachability), user management with last-active-admin guard, editable reference data (genres — one of them the default genre, which since v1.31.0 you can rename or change with **Make default** —, volume states, contributor roles, location node types), system settings (loans / providers / language / valuation / **logging level**), trash view + restore + permanent delete, configurable auto-purge after 30 days (since v1.30.0 the purge also removes the cover files of the titles it deletes).
- **Production observability** (v1.7.0+, completed in v1.7.1). Persistent daily-rotating log files with 30-day in-process purge. Admin-controlled log level (`trace` / `debug` / `info` / `warn` / `error` or full `tracing-subscriber` `EnvFilter` directives) flippable from `/admin > System` without a redeploy. Since v1.29.0 the Health tab also counts slow statements, failed connection waits, CSRF and API-key refusals (last 24 h and since start, in memory only). To monitor the container from Prometheus/blackbox or any uptime checker, probe `/health` — not `/`, where every cookieless request creates an anonymous session.
- **Built-in backup and restore** (v1.29.0+). One `.tar.gz` holding the whole database and every cover, written from **Admin → Backups** or on a schedule (hourly by default, only when something changed), rotated (last 24 h + one per backup day, 14 days by default), and restored from the same tab behind a safety backup of the current state. A cover check finds orphan and missing cover files and repairs them, refusing when the covers folder looks unmounted or the database looks like another library's. Needs the `./backups:/app/backups` mount below.
- **First-launch setup wizard.** Fresh installs walk through Admin → Providers → Preferences → Done.
- **Sidebar navigation, light or dark.** A sidebar on screens from 1024 px — every entry with its icon, grouped by role — that collapses to a column of icons (the browser remembers the choice), and a drawer on phones and tablets that ignores a barcode scanner's read while it is open. The theme toggle switches the whole interface between light and dark; without a choice mybibli follows the system, and printing is always light.
- **Mobile-aware + WCAG 2.2 AA accessible.** Dual-surface mobile UX (desktop tables collapse into cards, admin tabs into `<select>`), full keyboard navigation with shortcuts cheat-sheet (`?`), contextual help-icon tooltips, and an axe-core CI gate over the main surfaces (thirteen of them, listed in [`docs/accessibility-audit.md`](https://github.com/guycorbaz/mybibli/blob/main/docs/accessibility-audit.md) — the newer pages are not in the set yet).

## Quick start

### Minimal `docker-compose.yml`

```yaml
services:
  mybibli:
    image: gcorbaz/mybibli:latest
    ports:
      - "8080:8080"
    environment:
      DATABASE_URL: mysql://mybibli:${MYSQL_PASSWORD:?choose it in .env}@db:3306/mybibli?charset=utf8mb4
      HOST: "0.0.0.0"
      PORT: "8080"
      # v1.7.0+: persistent file logging + admin-controlled level.
      # Defaults below are production-safe; admins can flip the live
      # filter from /admin > System without restarting the container.
      MYBIBLI_LOG_LEVEL: info
      MYBIBLI_LOG_DIR: /var/log/mybibli
      # v1.7.1+: per-probe timeout for the /admin > Health
      # reachability check. Bump on fragile uplinks (default 10s
      # is conservative for home-NAS networks).
      MYBIBLI_PROVIDER_HEALTH_TIMEOUT_SECS: "10"
      # v1.21.0+, optional — AI agents (MCP endpoint /api/mcp). The `Host` names
      # an agent may use; the default only allows localhost. List the
      # NAS name/IP your agent reaches it by (a set value replaces the
      # default). See chapter 13 of the manual.
      # MYBIBLI_MCP_ALLOWED_HOSTS: "nas.local,192.168.1.10,localhost"
    volumes:
      # Issue #213 — cover JPGs MUST persist across container upgrades.
      # Without this mount, every `docker compose up -d` after a pull
      # destroys the writable layer and the cataloged covers vanish.
      # It also holds `.staging/`: covers proposed by an AI
      # agent and waiting for a librarian's decision (never served).
      - mybibli-covers:/app/covers
      # v1.7.0+ — persistent daily-rotating log files (Operator can
      # `docker compose exec mybibli tail -f /var/log/mybibli/mybibli.log.$(date -u +%Y-%m-%d)`).
      # Forensic-only; safe to wipe at any time. Drop this mount if
      # you only need `docker compose logs` (no on-disk retention).
      - mybibli-logs:/var/log/mybibli
      # v1.29.0+ — built-in backups (Admin → Backups). mybibli never
      # creates this folder: a bind mount, so the files sit on the host
      # where you copy them elsewhere. Create it first and keep it
      # private (`mkdir -p backups && chmod 700 backups`): each backup
      # holds password hashes and provider keys.
      - ./backups:/app/backups
    depends_on:
      db:
        condition: service_healthy

  db:
    image: mariadb:11
    environment:
      MARIADB_ROOT_PASSWORD: ${MYSQL_ROOT_PASSWORD:?choose it in .env}
      MARIADB_DATABASE: mybibli
      MARIADB_USER: mybibli
      MARIADB_PASSWORD: ${MYSQL_PASSWORD:?choose it in .env}
    volumes:
      - mybibli-db:/var/lib/mysql
    healthcheck:
      test: ["CMD", "healthcheck.sh", "--connect", "--innodb_initialized"]
      interval: 10s
      timeout: 5s
      retries: 5

volumes:
  mybibli-db:
  mybibli-covers:
  mybibli-logs:
```

Choose the two passwords (letters and digits) in a file named `.env`, next to it. On an existing install, write the present ones (`mybibli` and `changeme` with the former version of this file): MariaDB keeps those it was created with. The user manual, chapter 8, says how to change them.

```bash
MYSQL_PASSWORD=
MYSQL_ROOT_PASSWORD=
```

Run it:

```bash
docker compose pull
docker compose up -d
```

Open `http://localhost:8080`. The first-launch wizard greets you. Create the admin account. You're in.

### Environment reference

Configuration comes in two layers, and the distinction matters:

- **Deployment-time, environment variables** — database URL, host/port, cookie and CSP hardening, log directory, the dev/test overrides. There is no config file; the canonical reference with every variable commented is [`.env.example`](https://github.com/guycorbaz/mybibli/blob/main/.env.example) in the repo.
- **Run-time, the admin panel** — loan thresholds, session timeout, provider API keys and per-provider timeouts, interface language, time zone (dates and day boundaries on the pages; storage and the APIs stay UTC), valuation display, log level. These live in the database and are edited in **Admin → System**, taking effect on the next request with no restart. Several of them (`MYBIBLI_PROVIDER_HEALTH_TIMEOUT_SECS`, the provider API keys) *also* exist as environment variables: that is a one-shot seeding path for a fresh deployment, applied while the stored value is still the default. Once you save the setting in the panel, the panel wins and the variable is inert. `MYBIBLI_LOG_LEVEL` is different: it only sets the level of the start, until the settings are read; the level saved in **Admin → System → Logging** (`info` from the first start) then applies.

### Bind-mount alternatives (Synology DSM, journald shipping, etc.)

Both `mybibli-covers` and `mybibli-logs` can be swapped from Docker-named volumes to host bind mounts. Pick a host directory (e.g. `/volume1/docker/mybibli/covers`, `/volume1/docker/mybibli/logs`) and replace the volume line with `- /your/host/path:/app/covers` / `- /your/host/path:/var/log/mybibli`. The full operator manual (chapter 1 install + chapter 12 operations) walks through it — see [the GitHub release page](https://github.com/guycorbaz/mybibli/releases/latest) for the PDF.

## Tags

- `:latest` — tracks the highest semver release tag.
- `:1.34.0` (current), `:1.33.0`, `:1.32.0`, `:1.31.2`, `:1.31.1`, `:1.31.0`, `:1.30.0`, `:1.29.0`, `:1.28.1`, `:1.28.0`, `:1.27.0`, `:1.26.0`, `:1.25.0`, `:1.24.0`, `:1.23.0`, `:1.22.0`, `:1.21.0`, `:1.20.1` and every prior release tag back to `:1.1.0` — specific releases. Pin to a specific tag in production-style setups; tracking `:latest` is reasonable for homelab. The full tag list is on the [Tags tab](https://hub.docker.com/r/gcorbaz/mybibli/tags).
- **No `:dev`, no `:main`, no `:beta` published** — tagged releases only.

## Docs

- **End-user manual** (PDF, EN + FR) — attached to each [GitHub Release](https://github.com/guycorbaz/mybibli/releases), and committed to the repo at `docs/manual/mybibli-manual-{en,fr}.pdf` so a `git checkout vX.Y.Z` always carries the matching manual.
- **Operator README** — [github.com/guycorbaz/mybibli](https://github.com/guycorbaz/mybibli) — install + configure + run-locally + dev-stack.
- **Operations & debugging** (chapter 12 of the manual) — log location, tailing, log levels, structured JSON parsing, post-mortem grepping.
- **AI agents and proposals** (chapter 13 of the manual) — creating a *propose* key, allowing the agent's host, connecting Claude Code or another MCP client, reviewing proposals, expected tomes.
- **Auth threat model** — [docs/auth-threat-model.md](https://github.com/guycorbaz/mybibli/blob/main/docs/auth-threat-model.md) — what CSRF protects, what session cookies do, why the single-tenant LAN/NAS shape lets us simplify some auth surfaces.
- **Roadmap + release timeline** — [guycorbaz.github.io/mybibli/roadmap.html](https://guycorbaz.github.io/mybibli/roadmap.html).

## Contributing / issues / requests

- Bugs, feature requests, change requests: [github.com/guycorbaz/mybibli/issues](https://github.com/guycorbaz/mybibli/issues)
- Coding conventions, architecture rules, Foundation Rules: [CLAUDE.md](https://github.com/guycorbaz/mybibli/blob/main/CLAUDE.md)
- CI/CD pipeline + release procedure: [docs/ci-cd.md](https://github.com/guycorbaz/mybibli/blob/main/docs/ci-cd.md)

## License

[GNU AGPL v3 or later](https://github.com/guycorbaz/mybibli/blob/main/LICENSE). If you run a modified version (including hosted-as-a-service), you must offer the corresponding source to your users.
