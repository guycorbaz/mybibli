<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/mybibli-logo/svg/mybibli-logo-dark.svg">
    <img src="docs/mybibli-logo/svg/mybibli-logo.svg" alt="mybibli" width="440">
  </picture>
</p>

![CI](https://github.com/guycorbaz/mybibli/actions/workflows/ci.yml/badge.svg?branch=main)
[![Version](https://img.shields.io/github/v/tag/guycorbaz/mybibli?label=version&sort=semver&color=blue)](https://github.com/guycorbaz/mybibli/releases)
[![License: AGPL v3](https://img.shields.io/badge/license-AGPL--3.0--or--later-lightgrey)](LICENSE)
[![Docker Pulls](https://img.shields.io/docker/pulls/gcorbaz/mybibli?logo=docker&label=docker%20pulls)](https://hub.docker.com/r/gcorbaz/mybibli)

<h3 align="center">Your home library, catalogued in a scan.</h3>

<p align="center">
Catalogue, shelve and lend the books, comics, CDs and films of your household —<br>
a self-hosted web app that runs on your own NAS and stores every piece of data at home.
</p>

<p align="center">
  <a href="#quick-start">Quick start</a> ·
  <a href="https://guycorbaz.github.io/mybibli/">Website</a> ·
  <a href="docs/manual/mybibli-manual-en.pdf">User manual</a> ·
  <a href="https://guycorbaz.github.io/mybibli/roadmap.html">Roadmap</a>
</p>

<p align="center">
  <img src="docs/screenshots/01-home-desktop-en.png" alt="mybibli home page — the sidebar on the left (Home, Catalog, Locations, Series, Borrowers, Loans, Wish list, Labels, Proposals, Admin), and on the right the search bar, genre filters, dashboard counters and recent additions." width="820">
</p>

## Why mybibli

A spreadsheet tells you what you own. mybibli also tells you **where it is, who has it, and what is missing** — and you fill it mostly by scanning barcodes, not by typing.

It was built for one real household library: more than a thousand volumes of books, French comics, CDs and films. It is used there every day, and the rough edges found on those shelves are what gets smoothed out next.

## What it does

📷 **Scan, and the book fills itself in.**
Scan an ISBN or EAN barcode — with a USB scanner, or just type it — and mybibli looks the title up for you: author, publisher, cover, summary. It draws on the BnF, Google Books, the Library of Congress and Open Library for books (the BnF and Google Books for comics), with K10plus filling in classification data, MusicBrainz for CDs, and OMDb and TMDb for films (a free API key each; barcode matches there are hit-and-miss). You scan the next one while it searches.

📚 **Books, comics, music and films.**
Each medium gets its own fields and its own sources. Comics get what collectors expect: series, tome numbers, and omnibus editions that hold several tomes in one book.

🧭 **Know where every volume is.**
Describe your home your way — room, bookcase, shelf, box — and give each shelf a barcode label — mybibli tells you the next free number to print. Shelving a pile of books is then one scan for the shelf and one per book. Scanned the wrong shelf? Undo it within 30 seconds.

🔁 **Lend without losing track.**
Record who borrowed what in a couple of scans. Overdue loans stand out on the dashboard, and when a book comes home, the catalogue puts it back on the shelf it left from.

🧩 **See the gaps in your series.**
Each series page shows the tomes you own and the holes between them. One click sends a missing tome to your wish list — printable for the bookshop — and scanning it once bought fills the gap when its ISBN is known.

🤖 **An AI assistant that proposes — you decide.**
Connect an AI agent (Claude, or any MCP client) and let it suggest missing series, better metadata, covers, labels or estimated values — each with the sources it used. It never changes your catalogue itself: you compare each proposal with what you have, edit it if needed, then accept or reject it.

💾 **Backups built in.**
The whole catalogue and every cover in one file, written on a schedule or at the click of a button, with old backups rotated away. Restoring one takes a few clicks on the admin page, and mybibli first saves a safety copy of the current state, just in case.

🏠 **Yours, at home.**
No cloud service required, no mybibli account anywhere, no telemetry. The family can browse without signing in; librarians catalogue and lend; an admin runs the rest. In English, French, German and Italian, keyboard-friendly, at home on a phone, with automated accessibility checks (axe-core, WCAG 2.2 AA rules) on its main pages.

## A closer look

<p align="center">
  <img src="docs/screenshots/04-locations-desktop-en.png" alt="mybibli locations page — a tree of rooms, bookcases and shelves with their barcodes and the number of volumes each holds." width="820">
  <br>
  <em>Locations — your home as a tree of rooms, bookcases and shelves, each with its barcode and its count of volumes.</em>
</p>

<p align="center">
  <img src="docs/screenshots/10-admin-health-desktop.png" alt="mybibli admin Health tab — counts, database version, disk usage and the reachability of each metadata source." width="820">
  <br>
  <em>Admin → Health — what the instance holds and whether each metadata source answers.</em>
</p>

<p align="center">
  <img src="docs/screenshots/09-audit-desktop.png" alt="mybibli shelf-audit page — volumes flagged for a physical check, sorted by location." width="820">
  <br>
  <em>Shelf audit — flag the volumes to check, then walk the shelves in order.</em>
</p>

## Quick start

mybibli runs as two containers on any x86-64 machine with Docker — the app, from the image published on Docker Hub ([`gcorbaz/mybibli`](https://hub.docker.com/r/gcorbaz/mybibli)), and a MariaDB database. Save this as `docker-compose.yml`, replacing the two passwords:

```yaml
services:
  mybibli:
    image: gcorbaz/mybibli:latest
    ports:
      - "8080:8080"
    environment:
      DATABASE_URL: mysql://mybibli:change-me@db:3306/mybibli?charset=utf8mb4
    volumes:
      - covers:/app/covers
      - ./backups:/app/backups
    depends_on:
      db:
        condition: service_healthy
    restart: unless-stopped

  db:
    image: mariadb:10.11
    command: [--character-set-server=utf8mb4, --collation-server=utf8mb4_unicode_ci]
    environment:
      MARIADB_ROOT_PASSWORD: change-me-too
      MARIADB_DATABASE: mybibli
      MARIADB_USER: mybibli
      MARIADB_PASSWORD: change-me
    volumes:
      - db:/var/lib/mysql
    healthcheck:
      test: ["CMD", "healthcheck.sh", "--connect", "--innodb_initialized"]
      interval: 10s
      retries: 10
    restart: unless-stopped

volumes:
  db:
  covers:
```

Then:

```bash
mkdir -p backups && chmod 700 backups   # mybibli writes its backups here, and never creates the folder
docker compose up -d
```

Open `http://<your-nas>:8080`: a short setup wizard creates the admin account and asks for your preferences. Most settings are then made from the admin page.

**Keep it on your home network.** mybibli is built for one household on one local network, not for the open internet. To reach it from outside, use a private tunnel (Tailscale, WireGuard, your router's VPN), or a reverse proxy terminating TLS with `MYBIBLI_COOKIE_SECURE=true`. Never forward a port to it. The reasoning is in [`docs/auth-threat-model.md`](docs/auth-threat-model.md).

**Keep your data.** The database and cover volumes must survive upgrades, and the `backups` folder is worth copying off the NAS. Upgrading is pulling the new image and recreating the container; intermediate versions can be skipped (from 1.0.x, follow the manual). Every operator-facing variable is commented in [`.env.example`](.env.example); installation, upgrades, backup and restore are covered step by step in the [user manual](docs/manual/) ([English](docs/manual/mybibli-manual-en.pdf) · [French](docs/manual/mybibli-manual-fr.pdf)).

## Built with

Rust ([Axum](https://github.com/tokio-rs/axum), [SQLx](https://github.com/launchbadge/sqlx), [Askama](https://github.com/djc/askama)), MariaDB, [HTMX](https://htmx.org/) and [Tailwind CSS](https://tailwindcss.com/) — server-rendered pages, no JavaScript framework, a strict Content Security Policy, and more than 3,500 automated tests (unit, database integration and Playwright end-to-end) on every change.

## Get involved

mybibli is a personal project, shaped by one library. If yours holds something it handles badly, that is exactly the feedback it needs:

- questions and ideas → [Discussions](https://github.com/guycorbaz/mybibli/discussions);
- something broken → a [bug report](https://github.com/guycorbaz/mybibli/issues/new?template=bug_report.yml);
- a security problem → privately, through [`SECURITY.md`](SECURITY.md);
- code, translations, [good first issues](https://github.com/guycorbaz/mybibli/labels/good%20first%20issue) → the [contributing guide](CONTRIBUTING.md), which also holds the developer setup.

Issues are answered as time allows.

## Roadmap

Ideas under consideration — merging duplicate authors, an assistant that can correct more, a shelf plan for comics, running inside Home Assistant — are on the [roadmap page](https://guycorbaz.github.io/mybibli/roadmap.html). What each version brought is in the [release notes](https://github.com/guycorbaz/mybibli/releases).

## License

[GNU Affero General Public License v3.0 or later](LICENSE). If you run a modified mybibli for others, you offer them its source.
