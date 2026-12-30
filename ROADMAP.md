# mybibli Roadmap

Living plan for what ships next. The version slots are intentional, the
order is broadly stable, and the dates are deliberately absent — mybibli
is a side-project; we ship versions when they're ready, not when a
quarter ends.

The companion site at
[guycorbaz.github.io/mybibli/roadmap.html](https://guycorbaz.github.io/mybibli/roadmap.html)
gives the marketing-friendly view of the same plan. This file is the
canonical, complete one — including the patch-line maintenance policy
and the tech-debt parking lot.

## Versioning policy

mybibli follows [Semantic Versioning](https://semver.org/) 2.0.

- **Patch releases (`1.1.x`)** — bug fixes and known-failure
  resolutions only. No new features land on a patch line, no breaking
  changes, no schema migrations beyond what the fix strictly needs.
  Routine `docker compose pull && docker compose up -d` is always
  enough.
- **Minor releases (`1.2.0`, `1.3.0`, …)** — bundles of new features
  grouped by theme. Backwards-compatible; may ship additive schema
  migrations. The roadmap below is structured around these minors.
- **Major releases (`2.0.0`, …)** — reserved for breaking changes:
  schema migrations that drop columns, route renames, env-var removals.
  None planned at the time of writing — the
  [#206](https://github.com/guycorbaz/mybibli/issues/206) classification
  refactor is the only candidate, and even that may land on a minor if
  we find a backwards-compatible path.

## Now

**Current stable: [`v1.34.0`](https://github.com/guycorbaz/mybibli/releases/tag/v1.34.0)**
(2026-12-30) — more comfort on a phone, repeated login failures slowed down, and updated libraries.
**No migration, no new variable.** The section below has the detail; every release before it has
its own section further down, and this is the file that carries them — the
README carries no version, and the website tells the same story for a
different audience.

**Next:** further security hardening. Around February 2027, htmx 4,
unless a bug comes first. Later candidates, awaiting prioritisation: storing covers in the database ([#749](https://github.com/guycorbaz/mybibli/issues/749)), and a
shelving plan for comics ([#655](https://github.com/guycorbaz/mybibli/issues/655)). The base-path setting
for reverse proxies ([#492](https://github.com/guycorbaz/mybibli/issues/492)) comes later. Everything else open lives
in the issue tracker.

## v1.34.0 — at ease on a phone, and up to date *(shipped)*

Shipped 2026-12-30. **No migration, no new variable.** Back up, pull the image and
recreate the container (`docker compose up -d`).

- **Comfort on a phone** ([#826](https://github.com/guycorbaz/mybibli/issues/826), [#509](https://github.com/guycorbaz/mybibli/issues/509)): larger touch
  targets, visible field borders, no zoom when a field is entered.
- **Repeated login failures are slowed down** ([#830](https://github.com/guycorbaz/mybibli/issues/830)), and no
  account is ever locked. Behind a reverse proxy, list it in
  `MYBIBLI_TRUSTED_PROXIES`.
- **Libraries**: Rust 1.101, sqlx 0.9, rmcp 3.17, argon2 0.6 and others
  ([#681](https://github.com/guycorbaz/mybibli/issues/681)).
- **Values** ([#630](https://github.com/guycorbaz/mybibli/issues/630), [#632](https://github.com/guycorbaz/mybibli/issues/632)): decimal comma in German and Italian too,
  and a notice when the library's currency changed since a proposal.
- **Smaller fixes and cleanup**: [#701](https://github.com/guycorbaz/mybibli/issues/701), [#725](https://github.com/guycorbaz/mybibli/issues/725), [#727](https://github.com/guycorbaz/mybibli/issues/727), [#729](https://github.com/guycorbaz/mybibli/issues/729), [#734](https://github.com/guycorbaz/mybibli/issues/734), [#767](https://github.com/guycorbaz/mybibli/issues/767), [#774](https://github.com/guycorbaz/mybibli/issues/774), [#780](https://github.com/guycorbaz/mybibli/issues/780), [#807](https://github.com/guycorbaz/mybibli/issues/807).
- **Manual** (EN + FR): chapter 1, and *What's new in 1.34.0* in chapter 8.

## v1.33.0 — scan with a camera, and magazines too *(shipped)*

Shipped 2026-12-28. **No migration, no new variable.** Back up, look in the
Trash (first item), pull the image and recreate the container
(`docker compose up -d`).

- **The Trash empties again** ([#853](https://github.com/guycorbaz/mybibli/issues/853)): what has been there for more than
  30 days is deleted for good at the first start. "Delete permanently" no
  longer takes along a volume back in use.
- **Scan with a camera** ([#825](https://github.com/guycorbaz/mybibli/issues/825)), a phone's or a computer's, over HTTPS.
  Contributed by [@Baronvonbonbon](https://github.com/Baronvonbonbon).
- **Magazines** ([#828](https://github.com/guycorbaz/mybibli/issues/828)): their barcode works, and mybibli asks which
  issue it is. The result of any scan is now shown on the catalog page.
- **A bulk run only fills what is empty** ([#851](https://github.com/guycorbaz/mybibli/issues/851)).
- **Smaller fixes**: [#511](https://github.com/guycorbaz/mybibli/issues/511), [#628](https://github.com/guycorbaz/mybibli/issues/628), [#643](https://github.com/guycorbaz/mybibli/issues/643), [#835](https://github.com/guycorbaz/mybibli/issues/835), [#850](https://github.com/guycorbaz/mybibli/issues/850).
- **Manual** (EN + FR): chapters 2, 3, 5, 8, 10 and 12, and the glossary;
  *What's new in 1.33.0* in chapter 8.

## v1.32.0 — a tidy catalogue, in your language *(shipped)*

Shipped 2026-12-27. Epic 23, and the fixes of a full security review. **Two
automatic migrations, no new variable** (`APP_LANGUAGE` is no longer read) —
back up, pull the image and recreate the container (`docker compose up -d`),
then check your compose file (first item).

- **Security: the compose file.** The database is no longer published on the
  host and has no default password. An install made with an older file keeps
  it: the manual, chapter 8, *Closing the database port of an older compose
  file*, says how to change it.
- **Security: the rest of the review.** A new password ends the user's other
  sessions; covers come from public addresses only; no start if the
  built-in test accounts cannot be removed; no key, token or hash in the log.
- **Merge duplicates** ([#591](https://github.com/guycorbaz/mybibli/issues/591)):
  two titles or two contributors side by side, a choice for each value, the
  volumes, loans, labels and series follow. Administrators only, final.
- **The assistant corrects more** ([#589](https://github.com/guycorbaz/mybibli/issues/589)):
  media type, genre, language, ISBN, page count, a field to empty, a
  contributor to remove or whose role changes, a merge — always as a proposal.
- **Starting data in the chosen language** on a new install
  ([#819](https://github.com/guycorbaz/mybibli/issues/819)).
- **Every message in the reader's language** ([#800](https://github.com/guycorbaz/mybibli/issues/800),
  [#818](https://github.com/guycorbaz/mybibli/issues/818)), and **no error without a word**
  ([#796](https://github.com/guycorbaz/mybibli/issues/796), [#802](https://github.com/guycorbaz/mybibli/issues/802),
  [#805](https://github.com/guycorbaz/mybibli/issues/805)).
- **Author names from the BnF**: no more sentence stored as an author.
- **Manual** (EN + FR): chapters 1, 2, 3, 5, 6, 8, 10, 12 and 13, and the glossary; *What's new in 1.32.0*
  in chapter 8.

## v1.31.2 — setup wizard security, search and languages *(shipped)*

Shipped 2026-12-26. A patch on v1.31.1, outside any epic. **One automatic
migration, no new variable** — back up, pull the image and recreate the
container (`docker compose up -d`).

- **Security: the setup wizard.** Once an administrator exists, an
  unfinished wizard answers that signed-in administrator only; anyone who
  could reach the instance could use it to take over the account
  ([GHSA-h9qw-987m-qwfq](https://github.com/guycorbaz/mybibli/security/advisories/GHSA-h9qw-987m-qwfq)).
  An instance whose wizard was finished (`/setup` answers "not found") was
  not affected.
- [#811](https://github.com/guycorbaz/mybibli/issues/811) — a hyphenated word (Saint-Germain, J.-K. Huysmans) is found as
  it is written.
- [#816](https://github.com/guycorbaz/mybibli/issues/816) — German and Italian are stored as a user's language;
  [#815](https://github.com/guycorbaz/mybibli/issues/815) — the wizard pre-selects the reader's language as the default.
- [#817](https://github.com/guycorbaz/mybibli/issues/817), [#820](https://github.com/guycorbaz/mybibli/issues/820) — films and CDs take the language their source gives;
  TMDb is asked in the default language.
- [#812](https://github.com/guycorbaz/mybibli/issues/812) — one two-letter code per language from every source; the
  three-letter codes already stored are rewritten once at the first start.
- **Manual** (EN + FR): chapters 1, 2, 3, 5 and 7, *What's new in 1.31.2* in
  chapter 8.

## v1.31.1 — the language of new titles *(shipped)*

Shipped 2026-12-26. A patch on v1.31.0, outside any epic: a
first-priority bug reported by a user,
[@aplaceforallmystuff](https://github.com/aplaceforallmystuff). **No
migration, no new variable** — back up, pull the image and recreate the
container (`docker compose up -d`).

- [#810](https://github.com/guycorbaz/mybibli/issues/810) — **new titles are no longer saved as French by default.**
  `fr` was written whenever the source or the form gave no language. The
  *Default language* (*Admin → System*) is used instead, and the new
  title form is filled in with it.
- **Open Library's language is read.** The record often names it; mybibli
  ignored it.
- **A "French to check" filter** on the home page (Librarian and above)
  lists the titles saved as French with nothing to confirm it. They are
  corrected by hand: a wrong `fr` cannot be told apart from a right one,
  so nothing is rewritten.
- **Manual** (EN + FR): *The language of a title* in chapter 5, *What's
  new in 1.31.1* in chapter 8.

## v1.31.0 — first-priority bugs, and two requests from another library *(shipped)*

Shipped 2026-12-24. The closing release of epic 22: the four open
`priority:P1` issues first (Rule #27), then a bug and a change request
filed by an outside user, [@KoenR3](https://github.com/KoenR3), and
review findings — 10 issues, plus [#784](https://github.com/guycorbaz/mybibli/issues/784) fixed just after v1.30.0.
**Two migrations run at the first start** (the default genre recorded
in the settings; `series.name` compared without case or accents); **no
new environment variable, no new mount** — back up, pull the image and
recreate the container (`docker compose up -d`).

- **The default genre is found by its record** ([#788](https://github.com/guycorbaz/mybibli/issues/788), reported by
  @KoenR3). mybibli looked the default genre up by its French name
  "Non classé": once renamed, the next scan created a second one. It is
  now recorded by id (`default_genre_id`): rename it freely. *Admin →
  Reference data → Genres* shows a **Default** badge on its row and a
  **Make default** button on the others (no title changes genre);
  deleting the default genre is refused; the home page hides its chip
  by id. When no default is recorded, mybibli takes or creates the
  genre named "Uncategorized" in the instance's default language. The
  migration records the genre named exactly "Non classé": an instance
  that renamed it before upgrading checks the badge once.
- **A searchable series field, and a series created from the title
  page** ([#789](https://github.com/guycorbaz/mybibli/issues/789), requested by @KoenR3). The series selector of the
  title page is a search field: from two characters, at most 15 series
  whose name contains the text, those starting with it first, case and
  accents ignored; keyboard and screen-reader support of a combobox.
  When no series bears the typed name, the list offers *Create series
  "…"*: a *New series* window creates it without leaving the title,
  then the position field takes the focus. The field shows even in a
  library without any series. The contributor field uses the same
  combobox.
- **Library of Congress records read more closely** ([#504](https://github.com/guycorbaz/mybibli/issues/504)). Part
  number and part name (245 $n / $p) follow the title — "Star wars.
  Part 2, The clone wars"; a translator, an illustrator, an editor or
  any role other than author is no longer taken for an author; a book
  without a personal author gets its corporate or meeting main entry,
  with its subdivisions; an added corporate entry is an author only
  when the record says so. Titles already in the catalogue are not
  changed.
- **Search lookups fail loudly** ([#517](https://github.com/guycorbaz/mybibli/issues/517)). A database error while an
  exact hit (ISBN, V-code, `#<id>`) is completed answers the usual
  error — on the web, in API v1 and in the MCP tools — instead of a
  row without genre, author or volume count.
- **Restore edge cases** ([#740](https://github.com/guycorbaz/mybibli/issues/740)). A restore that succeeded and then
  failed while reloading its settings asks for a restart ("Do not
  restore the safety backup: restart mybibli, then log in again")
  instead of sending the reader to the safety backup; a restore that
  stopped before changing anything removes its own journal; the
  restore request is admitted like any other request, and refused with
  the maintenance answer while a restore runs.
- **Contributor races** ([#722](https://github.com/guycorbaz/mybibli/issues/722)). A find-or-create never returns a
  contributor trashed or renamed meanwhile; a Trash restore locks its
  own row only; a contributor name holds 255 characters, accented or
  not (it was counted in bytes); the background author fetch retries
  once on a deadlock; an accepted metadata proposal lists a credit
  added by hand meanwhile as already present.
- **Texts in the reader's language** ([#773](https://github.com/guycorbaz/mybibli/issues/773), [#710](https://github.com/guycorbaz/mybibli/issues/710)). A cover's
  alternative text ("Cover of …"), the progress dots of the setup
  wizard, the refusals of location creation and edit, the contributor
  messages of `/catalog` and the dismiss name of the generic error line
  follow the request's language; an audit refuses a literal word next
  to an interpolation in a template's `alt`, `aria-label`, `title` or
  `placeholder`.
- **Modal errors** ([#710](https://github.com/guycorbaz/mybibli/issues/710)). A failed Confirm shows its answer in the
  modal only when it is a mybibli message; a reverse proxy's error
  page, plain text or an empty body reads the generic line "Server
  error (N) — please try again."; a network error, a timeout or an
  abort keeps the modal open instead of closing it as a success.
- **Location messages that say what to do** ([#781](https://github.com/guycorbaz/mybibli/issues/781)). The parent
  chosen inside the location itself, an organisational location that
  still holds volumes (one message for one volume, one with the count),
  and a scanned L-code no location bears.
- **Documentation that tells only the truth** ([#785](https://github.com/guycorbaz/mybibli/issues/785), [#784](https://github.com/guycorbaz/mybibli/issues/784)).
  The manual and the Docker Hub overview no longer describe label
  printing or BDGest lookups, and say that K10plus only completes
  records; the shipped `docker-compose.yml` runs the published image
  instead of building from source, so the documented install works
  without the source tree.
- **Under the hood.** Bug priorities P1–P4 and Rule #27 ("a P1 is
  fixed first"); an epic smoke test from a blank browser.
- **Manual** (EN + FR): chapter 2 — the default genre, labels are read
  not printed; chapter 3 — finding the series, creating a series from
  the title page; chapter 5 — titles and authors from the Library of
  Congress, the eight sources; chapter 7 — "If mybibli asks for a
  restart"; *What's new in 1.31.0* in chapter 8.

## v1.30.0 — closing the backlog *(shipped)*

Shipped 2026-12-06. The closing release of epic 21, which spent one
epic closing issues rather than adding features: 29 issues (two closed by decision), most
of them deferred review findings. **No migration, no new
environment variable, no new mount** — back up, pull the image and
recreate the container (`docker compose up -d`).

- **The purge removes cover files** ([#744](https://github.com/guycorbaz/mybibli/issues/744)). The scheduled purge,
  the one at startup and *Delete permanently* in the Trash remove the
  `<id>.jpg` of each title they delete, after the commit, a regular
  file only. While a backup or a cover repair runs, or once a restore
  has started, they leave it for the cover check; the counts are in the
  purge's audit row. Files left by purges before 1.30.0 stay until a
  cover check repairs them. A backup archives only the covers of titles
  its database snapshot knows ([#756](https://github.com/guycorbaz/mybibli/issues/756)); the cover check says when it
  cannot read the next title number, and a repair stopped by an error
  shows the counts reached ([#752](https://github.com/guycorbaz/mybibli/issues/752)).
- **Forms answer on the form** ([#743](https://github.com/guycorbaz/mybibli/issues/743), [#732](https://github.com/guycorbaz/mybibli/issues/732)). The series and
  location edit forms show a change made meanwhile by someone else
  above the form, with the latest values; every location refusal (empty
  name, unknown type, a circular parent, organisational with volumes)
  shows under its field, with the typed values kept.
- **Text built by the server is translated** ([#761](https://github.com/guycorbaz/mybibli/issues/761), [#737](https://github.com/guycorbaz/mybibli/issues/737)). The
  location tree reads "1 volume" / "3 volumes" in the user's language;
  the minimal error page follows the request's language; an audit
  refuses untranslated words in markup built in Rust.
- **Error messages that say what to do** ([#759](https://github.com/guycorbaz/mybibli/issues/759), [#555](https://github.com/guycorbaz/mybibli/issues/555)). A
  contributor name already used, a backup gone or not a backup, a
  proposal that cannot be accepted from the page: each says what
  happened and what to do. The style guide gains the rules for two-part
  messages and field hints.
- **Scan and forms** ([#661](https://github.com/guycorbaz/mybibli/issues/661), [#667](https://github.com/guycorbaz/mybibli/issues/667), [#669](https://github.com/guycorbaz/mybibli/issues/669), [#672](https://github.com/guycorbaz/mybibli/issues/672),
  [#679](https://github.com/guycorbaz/mybibli/issues/679)). Lowercase L-codes (`l0042`) are read as `L0042` in the
  scan fields and the search, and the double-read guard ignores the
  case; the title page shows the ISSN and the UPC; a prefixed ISBN with
  a wrong check digit gets the check-digit refusal; `aria-invalid`
  follows a field's refusal; the API's `q=#<id>` answers an empty page
  past the first.
- **Sessions only when used** ([#699](https://github.com/guycorbaz/mybibli/issues/699), [#702](https://github.com/guycorbaz/mybibli/issues/702), [#703](https://github.com/guycorbaz/mybibli/issues/703),
  [#704](https://github.com/guycorbaz/mybibli/issues/704)). An anonymous session row is written only when the answer
  carries its CSRF token (a page with a form) — never for a redirect,
  a 304, JSON, an error or `HEAD`; a dead session cookie on a
  state-changing request gets the "session expired" refusal; a failed
  login page has its session again, so its language switch works; an
  IPv4-mapped peer matches the IPv6 networks of
  `MYBIBLI_TRUSTED_PROXIES`.
- **The log level, documented right** ([#552](https://github.com/guycorbaz/mybibli/issues/552)). The manual, the
  README, `.env.example` and the compose comments now agree: the level
  is set in *Admin → System → Logging*; `MYBIBLI_LOG_LEVEL` only
  governs the start. No code change.
- **Under the hood.** The E2E stack is stamped with the commit it was
  built from and `/health` returns it in `X-Mybibli-Build`
  ([#735](https://github.com/guycorbaz/mybibli/issues/735)); one test state builder and no test reading another's
  database ([#697](https://github.com/guycorbaz/mybibli/issues/697), [#757](https://github.com/guycorbaz/mybibli/issues/757), [#758](https://github.com/guycorbaz/mybibli/issues/758)); a sturdier E2E suite —
  language-neutral helpers, every modal Confirm waits for htmx, grep
  gates with a self-test ([#760](https://github.com/guycorbaz/mybibli/issues/760), [#723](https://github.com/guycorbaz/mybibli/issues/723), [#713](https://github.com/guycorbaz/mybibli/issues/713)); review Lows
  of epic 17 fixed or accepted ([#665](https://github.com/guycorbaz/mybibli/issues/665) and the lots above). An epic
  smoke test from a blank browser.
- **Manual** (EN + FR): chapter 7 — the purge removes cover files,
  what a backup keeps; chapter 1 — `MYBIBLI_LOG_LEVEL`,
  `MYBIBLI_TRUSTED_PROXIES`; chapter 2 — refusals on the location form,
  lowercase L-codes;
  chapter 3 — lowercase L-codes, the series conflict; chapter 12 — the
  log level rewritten; *What's new in 1.30.0* in chapter 8.

## v1.29.0 — fewer bugs, built-in backup, and daily-use fixes *(shipped)*

Shipped 2026-11-27. The closing release of epic 19, "fewer bugs, and
built-in backup" ([#657](https://github.com/guycorbaz/mybibli/issues/657), [#658](https://github.com/guycorbaz/mybibli/issues/658), [#708](https://github.com/guycorbaz/mybibli/issues/708) and review findings), and
epic 20, "daily-use fixes for the wish list, series and locations"
([#714](https://github.com/guycorbaz/mybibli/issues/714), [#715](https://github.com/guycorbaz/mybibli/issues/715), [#716](https://github.com/guycorbaz/mybibli/issues/716), [#524](https://github.com/guycorbaz/mybibli/issues/524), [#700](https://github.com/guycorbaz/mybibli/issues/700)). **Four additive
migrations** (contributor names unique among live rows, the two backup
settings, a location description); one new optional environment
variable, `MYBIBLI_BACKUP_DIR`; and **one new mount**: the backups
folder, `- ./backups:/app/backups` in the `volumes:` of the `mybibli`
service — mybibli never creates it. Back up first, fetch the
`docker-compose.yml` of this release (or add the line), create the
folder (`mkdir -p backups && chmod 700 backups`), pull the image and
recreate the container (`docker compose up -d`).

- **Built-in backups** ([#657](https://github.com/guycorbaz/mybibli/issues/657)). *Admin → Backups → Back up now*
  writes one `mybibli-<instance id>-<UTC stamp>.tar.gz` holding the
  whole database (Trash included, no session token) and every cover,
  with a `.sha256` beside it. Without the mount, a backup is refused
  and says why. *Admin → System → Backups* schedules them — every hour
  by default, written only when something changed, the first check ten
  minutes after the start — and the rotation keeps the last 24 hours,
  the newest backup and one per day for the last 14 days on which a
  backup was written (*Daily backups to keep*, 1 to 365). A backup of
  another instance is never deleted. The Health tab shows the last
  backup, the next check and any folder warning.
- **Restore from the Backups tab.** Every backup in the folder has
  *Restore…*: the file is checked first, the window states what will be
  replaced, a safety backup of the current state is written, other
  pages show a maintenance page for a minute or two, and everyone is
  logged out. A restore that fails puts the library back from the
  safety backup; restoring the safety backup undoes a restore. A backup
  written by an older mybibli is migrated after loading; a newer one is
  refused. Try a restore on a copy of the library first.
- **Cover check and repair** ([#658](https://github.com/guycorbaz/mybibli/issues/658)). *Check covers* lists the cover
  files no title owns and the titles whose cover file is missing;
  *Repair…* deletes the first and queues a new download for the second,
  each item checked again just before it changes, every repair audited.
  No repair is offered when more than half the covers in use are
  missing (a covers folder that looks unmounted), nor when an orphan
  file carries a number this database never gave (a database that looks
  like another library's). The first check on an existing library lists
  the files left by titles purged from the Trash ([#744](https://github.com/guycorbaz/mybibli/issues/744)).
- **Production watching** ([#708](https://github.com/guycorbaz/mybibli/issues/708)). The Health tab counts slow
  database statements, failed connection waits, CSRF refusals and
  API-key refusals over the last 24 hours and since the start, with the
  addresses refused most often; counts above their threshold are
  marked. In memory only, reset at restart.
- **Fewer bugs.** Deleting a location from the tree goes through the
  confirmation window, in the user's language ([#698](https://github.com/guycorbaz/mybibli/issues/698)). Simultaneous
  adds: an add and a title delete serialise, two posts of one V-code
  give one volume, a V-code held by a volume in the Trash is refused
  instead of reused, a contributor name is created once ([#541](https://github.com/guycorbaz/mybibli/issues/541),
  [#663](https://github.com/guycorbaz/mybibli/issues/663)). What the user reads: translucent window backdrops
  ([#712](https://github.com/guycorbaz/mybibli/issues/712)), an error above the viewport scrolled into view, focus
  kept after rejecting a proposal, the series list counting like the
  dashboard ([#689](https://github.com/guycorbaz/mybibli/issues/689), [#538](https://github.com/guycorbaz/mybibli/issues/538), [#519](https://github.com/guycorbaz/mybibli/issues/519)). Trash search by name works
  again ([#750](https://github.com/guycorbaz/mybibli/issues/750)).
- **Wish list: Remove** ([#714](https://github.com/guycorbaz/mybibli/issues/714)). Next to *Bought*, each entry has
  *Remove*, on the list, the mobile card and its page; the audit log
  records which.
- **A missing tome to the wish list** ([#715](https://github.com/guycorbaz/mybibli/issues/715)). Each gap of a series
  grid has *Add to wish list*: the tome becomes an expected tome of the
  series and a wish list entry in one go.
- **The series total and expected tomes** ([#524](https://github.com/guycorbaz/mybibli/issues/524)). The number of
  volumes of a closed series cannot go below a missing expected tome; a
  title restored from the Trash takes its positions back and says what
  became of an expected tome there.
- **A description for a location** ([#716](https://github.com/guycorbaz/mybibli/issues/716)). Up to 500 characters of
  plain text, shown on the location's page and returned by the API.
- **The location tree as a nested list** ([#700](https://github.com/guycorbaz/mybibli/issues/700)). Gone through with
  Tab, row by row; a fold button before a location, remembered by the
  browser.
- **Under the hood.** A stable E2E suite (V-code blocks per spec, no
  order dependency, a flaky test fails CI — [#685](https://github.com/guycorbaz/mybibli/issues/685), [#499](https://github.com/guycorbaz/mybibli/issues/499),
  [#528](https://github.com/guycorbaz/mybibli/issues/528), [#674](https://github.com/guycorbaz/mybibli/issues/674), [#554](https://github.com/guycorbaz/mybibli/issues/554)); one integration-test binary and a
  Docker build cache ([#717](https://github.com/guycorbaz/mybibli/issues/717)); `cookie` 0.18.3 and `url` 2.5.9
  (RUSTSEC-2026-0594, RUSTSEC-2026-0592); the audit now reads the
  markup built in Rust. Two blank-browser epic smoke tests.
- **Manual** (EN + FR): chapter 7 rewritten around the built-in backup,
  restore and cover check; step 1d of the installation, *The backups
  folder*; *What's new in 1.29.0* in chapter 8.

## v1.28.1 — two production fixes *(shipped)*

Shipped 2026-11-18. A patch on v1.28.0, outside any epic: two bugs
seen in production. **No migration**; one new optional environment
variable — back up first, pull the image and recreate the container
(`docker compose up -d`).

- [#695](https://github.com/guycorbaz/mybibli/issues/695) — **the location tree's buttons are visible again.** On
  `/locations`, the add / edit / delete buttons of each row showed only
  on hover, and the Docker image did not even ship the class that made
  them appear: they were invisible everywhere, and out of reach on a
  touch screen. They are now always shown, dimmed, and at full strength
  on hover, on keyboard focus and on touch screens. The image's
  stylesheet now reads the classes written in the Rust code, as a local
  build already did — the coloured backgrounds of some messages and the
  cover height on the title page come back with it.
- [#696](https://github.com/guycorbaz/mybibli/issues/696) — **no session row for requests that cannot use one.** An
  agent configured with `/mcp` instead of `/api/mcp` called a thousand
  times a day; each call stored an anonymous session and then was
  refused, and those inserts slowed the database until its connection
  pool timed out. Calls to `/api/*`, to unknown addresses and any
  request other than GET without a session cookie now store nothing;
  `/mcp` answers a 404 naming `/api/mcp`. Refusals and API-key logins
  now log the **client's address**. Behind a reverse proxy, set
  `MYBIBLI_TRUSTED_PROXIES` to the proxy's IP or network (for example
  `172.18.0.0/16`) so the address forwarded by the proxy is used; left
  empty, the address of the direct peer is logged and no forwarding
  header is trusted. The variable is passed by the `docker-compose.yml`
  of this release: fetch it again if you want to set it.
- **Manual** (EN + FR): *What's new in 1.28.1* in chapter 8; the
  installation chapter lists the new variable.

## v1.28.0 — maintenance *(shipped)*

Shipped 2026-11-12. The closing release of epic 18
([#506](https://github.com/guycorbaz/mybibli/issues/506), [#599](https://github.com/guycorbaz/mybibli/issues/599), [#526](https://github.com/guycorbaz/mybibli/issues/526), [#681](https://github.com/guycorbaz/mybibli/issues/681) in part), a
maintenance epic with no new feature. **No migration**, no new
environment variable, no new volume — back up first, pull the image and
recreate the container (`docker compose up -d`).

- **Every failed action explains itself.** When a button or a form
  fails, the reason appears at the top of the page in your language —
  "We couldn't find what you were looking for" for a record deleted in
  another tab, "'BD' already exists" for a duplicate genre — where some
  pages (a series, a borrower, a contributor, loans, the wish list)
  showed nothing at all and the others a generic "Server error (404)"
  ([#526](https://github.com/guycorbaz/mybibli/issues/526)).
- **The series API returns every series.** `GET /api/v1/series` used to
  stop at the first 25 series; it now returns them all, by name, like
  the genres and locations lists ([#599](https://github.com/guycorbaz/mybibli/issues/599)).
- **Accessibility.** The *Proposals* entry of the sidebar announces its
  label and the exact pending count from what it shows (WCAG 2.5.3);
  red *Delete* buttons keep AA contrast when hovered.
- **Dependencies up to date.** Rust crates to their latest compatible
  versions (the four *unsound* advisories gone), the MCP library
  `rmcp` 3.9.0 (one advisory ignore removed), Chart.js 4.5.1, htmx
  2.0.11, Tailwind CSS 4.3.5; CI on Node.js 24.
- **Pinned builds.** The image is built from exact versions of Rust
  (1.99.1), Node.js and Alpine, and Tailwind from a tracked lockfile, so
  two builds of one commit use the same tools
  ([#506](https://github.com/guycorbaz/mybibli/issues/506)).
- **Under the hood.** A blank-browser epic smoke test chains the
  dashboard chart, a visible error on a series page, the series API and
  an MCP `initialize`. The E2E jobs are back on `ubuntu-latest`
  (Playwright 1.65, [#660](https://github.com/guycorbaz/mybibli/issues/660)).
- **Manual** (EN + FR): *What's new in 1.28.0* in chapter 8; chapter 10
  has a new entry, *An action does nothing*; chapter 11 states that the
  reference lists are unpaginated.

## v1.27.0 — everyday entry *(shipped)*

Shipped 2026-11-11. The closing release of epic 17
([#651](https://github.com/guycorbaz/mybibli/issues/651), [#652](https://github.com/guycorbaz/mybibli/issues/652), [#565](https://github.com/guycorbaz/mybibli/issues/565), [#643](https://github.com/guycorbaz/mybibli/issues/643) items 1–2,
[#653](https://github.com/guycorbaz/mybibli/issues/653), [#656](https://github.com/guycorbaz/mybibli/issues/656)), drawn from the usage notes of the first comics
sessions on v1.26.0. **One additive migration** (a column of the
`mcp_skills` table), no new environment variable, no new volume — back
up first, pull the image and recreate the container
(`docker compose up -d`).

- **Stored ISBNs brought to one rule.** At the first start, a one-time
  repair rewrites every stored ISBN typed with separators, an `ISBN`
  prefix or as an ISBN-10 into its ISBN-13, so a later scan finds the
  title instead of creating a duplicate. Each rewrite is logged at
  `info` level. A title whose ISBN would collide with another live
  title is left untouched and logged (`warn`); the Trash never blocks a
  live title.
- **One ISBN rule for every form.** The manual *New title* form, the
  title edit form, the wish list *By ISBN* and the expected tomes read
  an ISBN as the scan does: separators and prefix removed, ISBN-10
  stored as ISBN-13, check digit verified.
- **Typed UPCs checked like scanned ones.** A product barcode typed in
  the manual form or the edit form gets the scan's warning under the
  field, with a box to keep it as entered; a 12-digit code with a wrong
  check digit is refused with its own message.
- **Default skills for the agent.** Four skills about comics
  (`comics-covers`, `comics-series-attach`, `comics-series-create`,
  `comics-title-spelling`) are inserted once per database,
  **inactive**: models an admin may read, edit and activate in
  *Admin → Skills*. A later release never updates them, and a deleted
  one never returns.
- **Add a volume from the title page.** A librarian types or scans a
  V-code in the *Volumes* section of a title, without going back to
  `/catalog`.
- **V-codes in any case.** `v0042` is read as `V0042` everywhere; a
  hand-created title no longer refuses its first volume.
- **Find a title by its number.** `#990` in the search field lists
  title 990 alone (a scan opens it), and the title page shows its
  number.
- **Fix.** A refused ISBN or UPC in the title edit form and in the wish
  list shows its message next to the field, instead of a generic error
  or nothing ([#676](https://github.com/guycorbaz/mybibli/issues/676)).
- **Under the hood.** A blank-browser epic smoke test chains a hand
  created title with a hyphenated ISBN, a lowercase V-code added from
  its page, a bare scan landing on the same title, a search by number
  and a default skill in Admin → Skills. The E2E jobs run on
  ubuntu-24.04 until Playwright is upgraded ([#660](https://github.com/guycorbaz/mybibli/issues/660)).
- **Manual** (EN + FR): *What's new in 1.27.0* in chapter 8; chapters
  3, 12 and 13 cover the new behaviour.

## v1.26.0 — what real use showed *(shipped)*

Shipped 2026-11-06. The closing release of epic 16
([#597](https://github.com/guycorbaz/mybibli/issues/597), [#630](https://github.com/guycorbaz/mybibli/issues/630), [#639](https://github.com/guycorbaz/mybibli/issues/639), [#587](https://github.com/guycorbaz/mybibli/issues/587),
[#638](https://github.com/guycorbaz/mybibli/issues/638), [#637](https://github.com/guycorbaz/mybibli/issues/637)), drawn from a first session on v1.25.0
and a reading of its production logs. **Two additive migrations** (the
purchase price thresholds, the `cover_uploads` table), no configuration
change — back up first, pull the image and recreate the container
(`docker compose up -d`).

- **Amounts on the volume page.** Librarians see the purchase price and
  the estimated current value with its date. Anonymous visitors do not.
- **Purchase prices from the agent.** `propose_volume_value` can propose
  the list price at publication without a current value, and can propose
  replacing a purchase price that looks wrong: negligible, or far from
  the list price. Thresholds in *Admin → System → Proposals* (default
  1.00 and a factor of 3). A librarian decides each one. A volume keeps
  two amounts.
- **Covers as files.** `POST /api/v1/cover-uploads` takes the image from
  a `propose` key and answers a single-use token, with the SHA-256 and
  dimensions received, for `propose_cover`. Base64 still works.
- **A warning on an irregular code.** A scanned code that is no known
  barcode shape shows the media-type choice with the reason, even when
  your last choice is remembered. Nothing is created until you choose,
  and the code is kept as entered.
- **Quieter nights.** The retry task logs a `WARN`, not an `ERROR`, when
  the nightly backup makes the database unreachable.
- **Under the hood.** `routes/catalog.rs` and `routes/titles.rs` are
  split below the 2 000-line limit. A blank-browser epic smoke test
  follows a warned code through a cover file and a purchase price.
- **Manual** (EN + FR): *What's new in 1.26.0* in chapter 8; chapters 3
  and 13 cover the new behaviour.

## v1.25.0 — the agent's next tasks *(shipped)*

Shipped 2026-11-05. The closing release of epic 15
([#602](https://github.com/guycorbaz/mybibli/issues/602)), ([#614](https://github.com/guycorbaz/mybibli/issues/614)), ([#590](https://github.com/guycorbaz/mybibli/issues/590)), ([#564](https://github.com/guycorbaz/mybibli/issues/564)).
**Four additive migrations** (a `time_zone` setting, the `mcp_skills`
table, the proposal kinds `series_update` and `volume_value`), no
configuration change — back up first, pull the image and recreate the
container (`docker compose up -d`).

- **Instance time zone** ([#602](https://github.com/guycorbaz/mybibli/issues/602)).
  Admin → System → *Time zone* (an IANA name, default
  `Europe/Zurich`). Pages show dates and cut days — *Added since*,
  overdue loans — in that zone; storage, the REST API and MCP agents
  stay UTC.
- **Skills for the agent** ([#614](https://github.com/guycorbaz/mybibli/issues/614)).
  A new Admin → *Skills* tab where an admin writes Markdown
  instructions (a slug name, a one-line description, a body up to
  64 KiB, an active flag, the trash). Agents receive them as MCP
  prompts (`prompts/list`, `prompts/get`), through the read-only
  `get_skill` tool, and listed in the connection instructions (the
  first 20). A skill grants no capability.
- **Series corrections** ([#590](https://github.com/guycorbaz/mybibli/issues/590)).
  `propose_series_update`: a corrected name, open / closed, the total
  of a closed series, and the removal of expected tomes that do not
  exist. A total below an owned position, or below a live expected tome
  the proposal does not remove, is refused with the positions named.
  The review shows current and proposed values side by side; accepting
  applies everything in one transaction.
- **Volume values** ([#564](https://github.com/guycorbaz/mybibli/issues/564)).
  `propose_volume_value`: a volume's current value in the library's
  default currency (no conversion, two decimals at most) and, only when
  the volume has no purchase price, the list price at publication,
  labelled as a stand-in. `get_title` now gives each volume's edition
  note, purchase price and current value with its date, and the default
  currency.
- **Value coverage** ([#564](https://github.com/guycorbaz/mybibli/issues/564)).
  `/stats/value` opens with the coverage of the estimates — live
  volumes, valued, share, oldest and newest estimate, estimates older
  than a year or undated — overall, per genre and per series (least
  covered first). The read tool `list_volumes_to_value` lists the
  volumes never valued first, then the oldest estimates (filters
  `series_id`, `genre`).
- **Fixes.** The per-currency totals no longer count volumes of deleted
  titles; the per-series totals count an omnibus once and ignore
  detached series assignments.
- **MCP.** 18 tools (new: `get_skill`, `propose_series_update`,
  `propose_volume_value`, `list_volumes_to_value`) and the `prompts`
  capability. Minor review findings deferred:
  [#627](https://github.com/guycorbaz/mybibli/issues/627),
  [#628](https://github.com/guycorbaz/mybibli/issues/628),
  [#630](https://github.com/guycorbaz/mybibli/issues/630),
  [#632](https://github.com/guycorbaz/mybibli/issues/632).
- **Under the hood.** A blank-browser epic smoke test follows a skill
  served to an agent, a series modification and a volume value from
  filing to acceptance.
- **Manual** (EN + FR): *What's new in 1.25.0* in chapter 8; chapters
  2, 3 and 13 cover the time zone, the Skills tab, the new proposals
  and the value coverage.

## v1.24.0 — the sidebar *(shipped)*

Shipped 2026-11-04. The closing release of epic 14
([#547](https://github.com/guycorbaz/mybibli/issues/547)): the top
navigation bar no longer fitted an admin's entries in French or German.
**No migration, no setting changed** — pull the image and recreate the
container (`docker compose up -d`).

- **Sidebar from 1024 px.** Every entry with its icon and label,
  grouped (Home · Catalog, Locations, Series · Borrowers, Loans, Wish
  list, Labels, Proposals · Admin, per role), the current page marked.
  Language, theme, log out and a **Collapse menu** button sit at its
  foot. Collapsed, it shrinks to a 64 px column of icons with tooltips,
  giving the width back to the tables; the Proposals badge becomes a
  pill on its icon. The browser remembers the choice.
- **Drawer below 1024 px** (phones and tablets). A slim top bar with
  the menu button opens the same navigation from the left, over a
  dimmed page; Escape, the dimmed page, the close button or a link
  close it. While it is open, the page behind does not scroll and a
  barcode scanner's read is ignored.
- **Home entry** at the top of the navigation (the logo still links
  home too).
- **The theme toggle really switches light / dark** — before, the
  whole interface followed the operating system and the toggle only
  changed the home-page cards. The browser remembers the choice;
  without one, mybibli follows the system. Printing is always light.
- **Fixes.** With browser storage blocked, the theme toggle, the scan
  sound and the list / grid toggle fall back to their defaults instead
  of breaking the page; the session-timeout and connection-lost notices
  sit at the bottom right again; the error page follows the chosen
  theme.
- **Under the hood.** One navigation source for the sidebar and the
  drawer; dark mode is class-based and screen-only; Tailwind now scans
  `static/js` (vendor files excluded). Playwright: 443 passed
  (2 skipped) at `--workers=2`, with new sidebar, drawer, responsive
  (360 → 1023 px × four locales × three roles) and blank-browser epic
  smoke tests.
- **Manual** (EN + FR): *What's new in 1.24.0* in chapter 8; chapter 3
  (the sidebar, the drawer, the theme) and chapters 2, 9, 11, 13 with
  new screenshots in each language.

## v1.23.0 — cataloguing for real *(shipped)*

Shipped 2026-11-04. The closing release of epic 13, planned from the
first mass entry session (2026-10-31 → 11-02, about 260 volumes), its
production logs and an agent session on the comics (371 proposals
filed). **Five additive migrations** (`metadata_fetch_retries`,
`data_repairs`, `titles.detected_tome`, a `label_attach` proposal kind
and a `volumes` proposal target) — back up first.

- **Scanning a pile**
  ([#574](https://github.com/guycorbaz/mybibli/issues/574),
  [#585](https://github.com/guycorbaz/mybibli/issues/585)). A double
  read within one second is ignored; re-scanning a V-code says
  "already recorded" or names the title that holds it, with a link; a
  failed shelving or a deleted active location is reported.
- **Throttled lookups retried**
  ([#583](https://github.com/guycorbaz/mybibli/issues/583)). A lookup
  that met a saturated provider goes on a retry queue, retried after
  15 min, 1 h, 4 h, 12 h and 24 h.
- **ISBN-10 stored as UPC**
  ([#584](https://github.com/guycorbaz/mybibli/issues/584)). At every
  start, printed titles catalogued before v1.21.0 with an ISBN-10 get
  their ISBN-13 and are looked up again through the retry queue; a
  collision with an existing ISBN-13 is logged until resolved by hand.
- **Plain-text descriptions**
  ([#578](https://github.com/guycorbaz/mybibli/issues/578)). HTML from
  Google Books, Comic Vine or an agent is converted to text; stored
  descriptions are repaired once at the first start (hand-edited ones
  untouched).
- **Move a volume to another title**
  ([#580](https://github.com/guycorbaz/mybibli/issues/580)) from its
  page; a loan follows the volume.
- **Dates added**
  ([#586](https://github.com/guycorbaz/mybibli/issues/586)). *Added on*
  / *Modified on* on title and volume pages; an *Added since* filter
  and an *Added* column and sort on the home page; *Recent cataloged*
  counts titles that received a volume. Days are cut in UTC
  ([#602](https://github.com/guycorbaz/mybibli/issues/602)).
- **Lists**: *Recent additions* follow the List/Grid toggle
  ([#577](https://github.com/guycorbaz/mybibli/issues/577)); the
  title-page series selector lists every series
  ([#576](https://github.com/guycorbaz/mybibli/issues/576)); volume
  lists show full location paths
  ([#582](https://github.com/guycorbaz/mybibli/issues/582)).
- **Tome numbers**
  ([#579](https://github.com/guycorbaz/mybibli/issues/579)). "Tome N" /
  "Volume N" display, inline position edit, a detected number as a hint;
  tome markers stripped from provider titles at (re-)download unless
  the title was edited by hand.
- **Agents: 14 MCP tools.** `list_labels` and `propose_label` — an
  agent proposes a management label on a doubtful title or volume
  ([#581](https://github.com/guycorbaz/mybibli/issues/581)); `get_title`
  and `search_titles` return dates, location paths, labels and the
  detected tome; an owned title may fill an expected tome by proposal
  ([#588](https://github.com/guycorbaz/mybibli/issues/588)); agent
  descriptions are converted to plain text at filing.
- **API key revocation** retried on a database deadlock instead of a
  server error ([#554](https://github.com/guycorbaz/mybibli/issues/554)).

Upgrade notes: the first start runs the one-time description repair
and the ISBN-10 conversion (both logged); titles left empty by a
saturated provider before the upgrade can simply be re-downloaded;
tome markers are stripped only on (re-)download — titles already
catalogued are not cleaned in bulk, and a real title shaped like a
marker ("L'Ennemi public n°1") needs one hand edit. Monitoring tip: point
an uptime or Prometheus/blackbox probe at `/health`, not `/` — every
cookieless request to `/` creates an anonymous session.

## v1.22.0 — proposals, after a first real use *(shipped)*

Shipped 2026-11-01. The closing release of epic 12, planned from the
first production agent session (2026-10-30: 352 proposals filed, 245
accepted, 190 titles improved). **No migration.**

- **Review in any order — staleness per field**
  ([#542](https://github.com/guycorbaz/mybibli/issues/542)). Accepting a
  cover no longer outdates a metadata proposal on the same title, nor the
  reverse. A proposal goes stale only when something it touches changed
  (a field, the cover), its title was deleted or re-identified by hand,
  or a proposed contributor role was deleted. Every cover write now
  stores a cache-busted URL.
- **Rejections by field and by image**
  ([#535](https://github.com/guycorbaz/mybibli/issues/535)). A rejected
  metadata proposal blocks each of its fields for the resubmission
  delay; a rejected cover blocks only the same image, so another image
  can be proposed at once.
- **The agent is told where mybibli already searched**
  ([#560](https://github.com/guycorbaz/mybibli/issues/560)). The MCP
  server's instructions list, per media type, the providers mybibli
  queries and how the lookup stops, so an agent looks elsewhere first —
  those sources may hold the record now.
- **The title can be proposed**
  ([#563](https://github.com/guycorbaz/mybibli/issues/563)). An agent can
  correct a title's main title (spelling, or the real title of a record
  named after its ISBN); an accepted correction keeps the other pending
  proposals valid.
- **A readable proposals list**
  ([#561](https://github.com/guycorbaz/mybibli/issues/561)). The subject
  opens the proposal, "View title" leads to the catalog, a line lists the
  proposed fields and a pending cover shows a thumbnail.
- **ISBN typed with hyphens or spaces**
  ([#502](https://github.com/guycorbaz/mybibli/issues/502)) is recognised
  at scan and in search.
- **Truncated JPEG covers refused**
  ([#558](https://github.com/guycorbaz/mybibli/issues/558)) — the fix
  first prepared as v1.21.1, which was withdrawn before any image was
  published.

Upgrade notes: proposals still pending at the upgrade keep the previous
staleness rule — have the agent file them again to benefit; metadata
rejections from before the upgrade now block per field; cover
rejections from before block nothing new.

## v1.21.0 — AI agents, under supervision *(shipped)*

Shipped 2026-10-29. The closing release of epic 11
([#493](https://github.com/guycorbaz/mybibli/issues/493)), whose three
leading fixes already shipped in v1.20.1. **Six additive migrations**
(the `propose` key scope, proposals and their items, expected tomes,
the equivalence key, the series a creation produced, line edits); no
existing column changes.

- **MCP server at `/api/mcp`.** An AI agent — Claude Code, Hermes Agent
  or any MCP client over streamable HTTP — connects with a new
  *Read + propose* API key (`mybibli_pr_…`, minted in Admin → API keys)
  and sees twelve tools: eight read tools (`search_titles`, `get_title`,
  `search_contributors`, `list_series`, `get_series`,
  `list_titles_without_cover`, `list_titles_with_incomplete_metadata`,
  `list_my_proposals`) and four propose tools (`propose_series_create`,
  `propose_series_attach`, `propose_title_metadata`, `propose_cover`).
  Every proposal cites its sources; the agent never changes the
  catalog. Built on `rmcp` pinned at `=3.8.0`, confined to `src/mcp/`.
  **LAN only:** requests are refused unless their `Host` is in
  `MYBIBLI_MCP_ALLOWED_HOSTS` (default `localhost,127.0.0.1,::1`) and
  any `Origin` is in `MYBIBLI_MCP_ALLOWED_ORIGINS` (default empty) —
  DNS-rebinding defence, deployment settings on purpose.
- **Proposals page (`/proposals`).** A navigation entry with a
  pending-count badge and a home-page indicator for Librarians and
  Admins. List with status and kind filters; detail with the sources,
  current and proposed values side by side (*New* / *Changed* badges),
  current and proposed cover. Lines can be edited or removed before
  accepting (with an audit trail); accept applies under locks and
  re-checks the live catalog — a proposal whose subject changed is
  marked *Outdated* and applies nothing. Accepted fields and covers
  count as edited by hand, so automatic metadata downloads never
  overwrite them. Reject takes an optional reason the agent reads back.
- **Resubmission delay.** After a rejection, an equivalent proposal is
  refused library-wide for 90 days by default (Admin → System →
  Proposals, 0–3650 days).
- **Expected tomes.** A series can name the tomes you do not own yet —
  by hand or from an accepted proposal. They fill their gap on the
  series page, go to the wish list in one click, and take their
  position automatically when the book is catalogued.
- **Cover staging.** A proposed cover is validated and re-encoded, then
  waits in `<COVERS_DIR>/.staging` on the existing covers volume — never
  served by `/covers`, shown to librarians only while pending, cleaned
  up by the scheduled purge. The server never downloads an
  agent-supplied URL. Revoking a key marks its pending proposals
  outdated and deletes their staged covers.
- [#496](https://github.com/guycorbaz/mybibli/issues/496) — **the
  navigation bar stays at the top** while scrolling, and switches to
  the hamburger menu below 1280 px (was 1024 px) so every entry fits
  on one line in all four languages.
- **Documentation.** New manual chapter 13, "AI agents and proposals"
  (EN + FR): connecting an MCP client, the tools, the review workflow,
  expected tomes, staging, and an MCP Inspector check for operators.

## v1.20.1 — three production fixes *(shipped)*

Shipped 2026-10-27. Three bug fixes from epic 11, **no migration**, no
setting change.

- [#497](https://github.com/guycorbaz/mybibli/issues/497) — **an
  ISBN-10 is recognised at scan.** Scanned on `/catalog` or on the home
  page, a ten-character ISBN used to be taken for a UPC and created a
  title with no metadata. It is now validated (trailing `X` included)
  and converted to its ISBN-13 — `2205001213` → `9782205001211` — for
  the duplicate check, the title row, the wishlist link and the
  provider chain; a home-page search by ISBN-10 finds the title too.
  One helper in `src/utils.rs` serves scan and search. Titles already
  catalogued under a raw ISBN-10 are **not** merged automatically: the
  owner cleans them up, and until then rescanning such a book creates a
  second title under the ISBN-13.
- [#495](https://github.com/guycorbaz/mybibli/issues/495) — **the
  Library of Congress answers again.** Since 2026-10-26 its JSON search
  (`www.loc.gov/books/?fo=json`) sits behind a Cloudflare bot challenge
  and the provider returned nothing. The provider now reads MARC 21
  through the SRU endpoint (`lx2.loc.gov`) that already supplied the
  six cataloguing zones since v1.14.0: title, subtitle, contributors,
  publisher, date, language, page count, description and Dewey, entity-
  decoded and NFC-normalised. The JSON path is removed; a challenge is
  logged as such and never retried. **Upgrade note:** SRU is reached
  over plain HTTP on **port 210** — a network that allows only outbound
  80/443 shows the Library of Congress as unreachable. English-language
  titles scanned since 2026-10-26 got no LoC data: use *Re-download
  metadata* on the title, or *Backfill metadata from libraries* on the
  Health tab.
- [#494](https://github.com/guycorbaz/mybibli/issues/494) — **the
  *Recent additions* triangle rotates** when the home-page section is
  open, including when the open state is restored from the last visit.
  CSS only.
- **Dependency fix** — `rustls` 0.23.45 → 0.23.46 and `rustls-webpki`
  0.103.15 → 0.103.16 for RUSTSEC-2026-0346, -0347, -0348, -0349 and
  [RUSTSEC-2026-0382](https://rustsec.org/advisories/RUSTSEC-2026-0382),
  caught by the daily `cargo audit`. Lockfile only.

## v1.20.0 — where the labels end *(shipped)*

Shipped 2026-09-23. One change request, **no migration**.

- [#489](https://github.com/guycorbaz/mybibli/issues/489) — **the admin
  Health tab shows the last volume number (V-code) and the last shelf
  number (L-code) in use, each with the next free number** —
  `V0142 (next: V0143)`. The librarian prints sheets of pre-generated
  barcode labels in advance and needs to know where the occupied range
  ends; since v1.12.0 that answer lived only on the `/catalog` info line
  ([#428](https://github.com/guycorbaz/mybibli/issues/428)). "Last" is
  the highest number ever printed, trashed items included, so a sticker
  already stuck on a book or a shelf is never reissued — the same rule
  `/catalog` follows, so the two surfaces never contradict each other.
  An empty catalog reads "none yet"; `V9999` reads "none left".
- **Dependency fix** — `rustls` 0.23.40 → 0.23.45 for
  [RUSTSEC-2026-0285](https://rustsec.org/advisories/RUSTSEC-2026-0285)
  (TLS 1.3 handshake messages accepted across encryption-level
  boundaries; medium), caught by the release-cut `cargo audit`. Affects
  the outbound HTTPS client used for metadata lookups; no code change.

## v1.19.0 — the security review *(shipped)*

Shipped 2026-09-11. Three change requests, **no migration**, one
documentation sweep. The review that produced them was run on 2026-08-18
against the v1.18.0 code, with a stated attacker model: local network
plus a private tunnel, never a port forwarded to the internet.

- [#478](https://github.com/guycorbaz/mybibli/issues/478) — **the Trash
  panel's Restore button reaches a route that exists.** It had rendered
  a link to `/admin/trash/{table}/{id}/restore` since story 8-6; that
  route was never registered, so every click returned a 404 that HTMX
  does not swap — no restore, no error, nothing at all. The route is
  registered as POST rather than the GET the button emitted, so it rides
  the CSRF layer; where restoring would clash with a relationship formed
  since the deletion, a modal names the conflict before clearing it.
  The suite had stayed green throughout because `TrashService::restore`
  was only ever called from `#[cfg(test)]`.
- [#480](https://github.com/guycorbaz/mybibli/issues/480) — **the seed
  gate hard-deletes its artefacts.** It had soft-deleted the seeded
  `admin` / `librarian` rows, leaving them in the Trash for thirty days
  with the passwords published in `SECURITY.md` intact, plus a session
  row whose token is in the git history. Harmless while Restore was
  broken; #478 is what made it urgent, and the two had to land in that
  order. Upgrading instances purge whatever their old gate left behind.
- [#479](https://github.com/guycorbaz/mybibli/issues/479) — **a cover
  decode runs under an allocation budget.** The 10 MiB cap bounded the
  compressed bytes, not the memory: a few hundred bytes of PNG can
  declare gigabytes of RGBA, and the OOM killer would take the container
  down with every request in flight. 64 MiB and a 10 000 px per-side
  ceiling; the download side now streams with a hard cap instead of
  trusting `Content-Length`. The path that matters is the provider
  chain, where the bytes are not ours.

Also in this release: the CI actions are pinned by commit SHA with a
daily RustSec advisory scan ([#481](https://github.com/guycorbaz/mybibli/pull/481)),
the network posture is stated where an operator will actually read it
([#482](https://github.com/guycorbaz/mybibli/pull/482)), the
community-health files landed
([#477](https://github.com/guycorbaz/mybibli/pull/477)), and a
documentation audit closed fourteen findings across every surface
([#487](https://github.com/guycorbaz/mybibli/pull/487)) — K10plus finally
documented, the shelf-audit chapter describing the feature that shipped
three releases ago rather than a workaround, a route reference covering
all 148 routes instead of 82.

## v1.18.0 — management labels *(shipped)*

Shipped 2026-08-18. One issue, **one additive migration**, three reviewed tranches.

- [#443](https://github.com/guycorbaz/mybibli/issues/443) — **a vocabulary for the work in progress.** Genres classify a book for the reader; volume states describe a copy's condition. Neither says "I am not sure this record is right, come back to it". Labels do: an admin defines the vocabulary in *Administration → Reference data*, and a librarian puts any of it on a title or on a volume, from the same list. A `/labels` page shows the vocabulary with its usage, drills down to the members of one label, and links through to the item so it can be fixed.

  Three things about the design are worth recording, because each was a decision rather than a default:

  **Usage is the sum of two join tables.** A label spans titles and volumes, so the deletion guard counts both. A guard looking at one of them would report a plausible zero for a label carried by fifty volumes and delete it off every shelf without a word — the failure mode that shaped the whole model layer, and the one the integration tests exercise in each direction.

  **The member list is two sections, not one merged table.** A title row wants cover / title / contributor / genre; a volume row wants V-code / parent title / location / state. Merging them would either duplicate columns or flatten to their intersection. Each section pages independently, and an empty one states its emptiness rather than disappearing — "no volumes carry this label" has to stay distinguishable from "that section failed to load".

  **Anonymous visitors are excluded by not asking.** The detail handlers skip the label queries entirely rather than loading them and hiding them, so there is no code path on which a label name reaches a visitor. The nav entry sits inside the Librarian+ block, and the endpoints refuse rather than merely hiding the affordance.

  Two pre-existing guards caught defects in this work that review had not: the #424 contrast audit rejected `text-stone-400` in the new fragment and named the correct tier, and `responsive-layouts.spec.ts` measured an 86px tablet overflow from the new nav entry. **The nav bar therefore switches to its menu at 1024px instead of 768px** — a deliberate change affecting every role, chosen over hiding the single entry, which would have left `/labels` reachable by URL only between 768 and 1023px.

## v1.17.0 — metadata clarity *(shipped)*

Shipped 2026-08-18. Two issues, **no migration**.

Both came from the same production user, reported eight months apart, and auditing each one before writing code changed what got written. Neither turned out to be the defect it was filed as; both were the interface failing to say something true.

- [#202](https://github.com/guycorbaz/mybibli/issues/202) — **a failed lookup now says why.** The chain has distinguished every failure cause since v1.11.0 — no result, throttled, unavailable, network failure, per-provider timeout — but each one went to the log and reached the user as a single "no metadata found". That one message covered three situations calling for opposite reactions: nobody holds the book (catalogue it by hand; no key and no retry will help), a source was busy or too slow (worth pressing again in a few minutes), or a source was never asked for want of an API key (one field in Administration → System). Pressing *Re-download metadata* now names which, and names the sources — untranslated, as in the v1.15.0 provenance badge. No new detection logic was written: the diagnosis existed, only its retention was missing.

  One conflation had to be repaired at the source. OMDb and TMDb, given no API key, returned the same "found nothing" as a genuine empty search — the very distinction this work exists to draw. They now report the missing key as such.

  The diagnosis is produced on demand rather than stored: provider availability is episodic, so a reason recorded three weeks ago would describe a world that no longer exists — and persisting it would have cost a migration for a worse answer. **Tier 3 (retrying one specific provider) was dropped**: once the message names the source and the reason, a targeted retry does what the ordinary one does, with one more control to learn.

- [#206](https://github.com/guycorbaz/mybibli/issues/206) — **which of genre and Dewey a fetch may overwrite.** The report asked that the genre stop being overwritten automatically. It already was not, three times over: no provider returns a genre, `genre_id` is absent from the fetch UPDATE, and the edit-tracking helper excludes it. There was no defect. What the form never said is that the neighbouring field behaves the *opposite* way — the Dewey code **is** provider-filled, and keeps being so until the first manual edit records the value as yours. Read from the form alone, that asymmetry inverts, which is very likely how the report came to be written.

  Both fields now sit in a **Classification** section stating the difference; publication date, being bibliographic, stays outside it. A guard in the code fails the build if a metadata fetch ever writes the genre — the interface makes a promise, and nothing else was enforcing it.

## v1.16.0 — K10plus bibliographic coverage + admin recovery *(shipped)*

Shipped 2026-08-17. Four issues, **no migration**, two release candidates.

- [#450](https://github.com/guycorbaz/mybibli/issues/450) — after v1.14.0 added the Library of Congress, 38 English-prefix titles still carried none of the six UNIMARC-aligned fields. Six catalogues were probed before one qualified: Jisc Library Hub is licence-gated (403 anonymously), the British Library's SRU and linked-data endpoints no longer answer at all, Harvard LibraryCloud holds none of them, Open Library was already ruled out. **K10plus**, the German union catalogue, answers anonymous SRU with MARC 21 XML under CC0 — the cleanest licence in the chain — and reads through the existing `metadata::marc` parser, so it needed only a provider declaring `supplies_marc_zones()`. It recovered 18 of the 38, every one of them, and 45 titles / 100 zones across the whole catalog. The requests are gated by ISBN prefix (978-0/1/2/3) so the 1 req/s limiter only paces calls that can plausibly hit; the 978-2 gate acts as a free second opinion on titles the BnF answered without zones, and earned its place with 9 completions.
- [#459](https://github.com/guycorbaz/mybibli/issues/459) — an administrator locked out of a single-tenant install previously needed a MariaDB console to get back in. `MYBIBLI_RESET_ADMIN` reads once at startup, resets exactly one account, and is consumed — leaving the variable set in `docker-compose.yml` does not re-arm it.
- [#457](https://github.com/guycorbaz/mybibli/issues/457) — the next-free L-code proposal ignored soft-deleted rows, so it could propose a code a deleted location still held and the save then failed on the UNIQUE constraint. It now counts deleted rows and proposes the lowest genuinely free code.
- [#458](https://github.com/guycorbaz/mybibli/issues/458) — four E2E specs failed intermittently, which is worse than failing outright: it trains the reader to re-run rather than to read. Three distinct root causes, all fixed at the source rather than papered over with waits.

**On the two release candidates.** rc.1 was withdrawn before publication: its own release gate caught a rate-limiter contention bug — the trait-exposed 1 req/s limiter serialised the zone-completion pass under parallel load, 82 K10plus calls per E2E run. rc.2 added the prefix gate and shipped to production for measurement. Its backfill log then settled the decision, and did so without the database: the `Title metadata resolved` event carries `unimarc_zones_populated`, so the affected population reconstructs from the log files alone — the 29 July baseline of 38 was reproduced 19 days after the fact, validating the instrument before it was trusted on the new run. The pre-registered acceptance threshold (19 of 38) was missed by a single title; it was overridden deliberately, because it scored the provider solely on the hardest population in the catalog and ignored the 27 further titles it completed elsewhere. The 20 titles that remain empty cluster by publisher — two UK small presses and a scatter of print-on-demand imprints — and are recorded on the issue as not automatically recoverable by any catalogue source probed.

## v1.15.0 — metadata provenance + accessibility *(shipped)*

Shipped 2026-08-13. Four issues, **one additive migration**.

The bundle came out of a review of the production logs on the household NAS covering 14 July to 13 August: 30 days of daily rotation, one process, no restart since the v1.14.1 deployment.

- [#202](https://github.com/guycorbaz/mybibli/issues/202) — the provider chain always knew which provider answered and then threw it away, so a librarian facing a thin record could not tell "the BnF answered but holds little" from "nothing answered at all". Titles now carry `metadata_source` and the detail page names it. The provider name is not translated — it is a proper noun. Tier 1 of three: the structured failure surface and per-provider retry stay open on the issue, and both depend on this one. A cache hit resolves metadata without naming a provider, so the write is skipped rather than erasing a previously recorded source.
- [#424](https://github.com/guycorbaz/mybibli/issues/424) — `text-stone-400` sat at 2.41:1 on the page background, below the WCAG 2.2 AA floor of 4.5:1. Measuring first changed the fix the issue proposed: `text-stone-500` still fails at 4.40:1 on the hover shade the locations rows take, so those controls went to `text-stone-600`. The home badge turned out to fail in **both** themes, not just light. Enforcement is now two-level — a static template audit plus a spec that seeds data before running axe, because both offending elements only render when the catalog is not empty and CI had been passing on scheduling luck.
- [#419](https://github.com/guycorbaz/mybibli/issues/419) — a third retry tier (60 s) for bulk metadata runs. Production evidence: of 25 throttled titles, 12 were rescued at 5 s and 4 at 20 s, leaving 9 written off with the schedule exhausted. The measurements also settled a standing hypothesis — **spacing requests further is not the lever**: the median gap before a 503 (4.24 s) and before a success (4.19 s) are indistinguishable, and the 503 rate does not follow the call rate. Roughly one unauthenticated Google Books call in two fails during a storm, independent of pacing. Per-title, so a clean run pays nothing.
- [#449](https://github.com/guycorbaz/mybibli/issues/449) — the startup line carried the full 40-character commit while its own documentation called it short. Shortened at emission, keeping the full hash on the struct for any future surface.

Upgrade: image swap plus one automatic additive migration. Rolling back to v1.14.1 is clean — the new column is nullable and unread by the previous binary.

## v1.14.1 — build identity in the log *(shipped)*

Shipped 2026-07-28. One issue, **no migration**.

- [#447](https://github.com/guycorbaz/mybibli/issues/447) — the startup log line now carries the version, the git commit the image was built from, and the build profile. Confirming which release is running previously meant leaving the log file for the host's `docker-compose.yml` — a detour made worse by releases with no migration, which leave no other trace to infer the version from. The commit is stamped in by CI as a Docker build argument; a locally-built binary reports `unknown` rather than claiming a commit it cannot verify.

## v1.14.0 — cataloging fixes + Library of Congress MARC 21 *(shipped)*

Shipped 2026-07-28. Four issues, **no migration** — reuses the columns added by #389, so the upgrade is an image swap against an unchanged schema and rolling back to v1.13.0 stays clean.

- [#440](https://github.com/guycorbaz/mybibli/issues/440) — `severity:high`. Cataloguing several UPC-identified items (typically CDs) in a row left the previous title active after the first, so the next volume label attached to the wrong item or failed with a misleading "not found". All scan paths now share one context activation.
- [#441](https://github.com/guycorbaz/mybibli/issues/441) — a V-code scan whose active title had been deleted reported "not found", blaming the label. It now reports that no item is active and clears the stale context.
- [#442](https://github.com/guycorbaz/mybibli/issues/442) — deleting a volume left its V-code locked until an admin purged it from the Trash, and the error named the owner "?". The label is now reusable; the previous copy's details are discarded and audited. Refused when the volume carries loan history, which reuse would re-attribute to a different copy.
- [#439](https://github.com/guycorbaz/mybibli/issues/439) — the Library of Congress provider now also fetches MARC 21 records over SRU, filling the six UNIMARC-aligned fields for English-language books. The two national libraries complete each other field by field, first source wins. Measured reach: ISBN prefixes 9780/9781 only — **French-prefix titles the BnF could not describe stay empty**. The Health-tab action is renamed *Backfill metadata from libraries*.

## v1.13.0 — UNIMARC-aligned cataloging *(shipped)*

A UNIMARC-themed feature minor on v1.12.0 (shipped 2026-07-24). One automatic, additive migration; no operator action required (the backfill below is optional and on-demand).

- [#389](https://github.com/guycorbaz/mybibli/issues/389) — **UNIMARC-aligned cataloging fields (Palier 1).** Titles carry six new bibliographic fields mapped to their UNIMARC zones: statement of responsibility (200$f), edition statement (205$a), collection title + number (225$a/$v), general note (300$a), original title (500$a). Captured automatically from the BnF at scan time, rendered on the title page when present, never overwriting manually edited values. The authoritative field⇄zone mapping ships as [`docs/unimarc-mapping.md`](docs/unimarc-mapping.md). A new Health-tab bulk action — **Backfill metadata from BnF** — re-runs the lookup for every coded title to fill the new fields on catalogs built before the upgrade (shares the pacing/back-off/lock of the cover refetch). Palier 2 — record import/export (ISO 2709 `.mrc` / UNIMARC XML) — was dropped on 2026-08-17: SIGB record exchange makes no sense for a household library, so the UNIMARC work stops at the internal-model alignment.
- [#434](https://github.com/guycorbaz/mybibli/issues/434) — **Cataloging log summary.** Each metadata resolution logs one `info` summary line (cover resolved? how many UNIMARC fields filled?), making backfill runs auditable from the log file.

## v1.12.0 — cover sources + label helper *(shipped)*

A 2-issue feature minor on v1.11.0 (shipped 2026-07-11, same day). No migration, no operator action.

- [#427](https://github.com/guycorbaz/mybibli/issues/427) — **Two new cover sources.** When metadata resolves without a cover, the chain now tries the *BnF Couvertures* service (legal-deposit cover scans — the strongest source for FR/CH publishers, print-quality images) and *Inventaire.io* (libre community database, strong on FR comics/manga) before the Open Library fallback. Live-tested against the production catalog: 53 of the 112 missing covers (47%) become recoverable. Also fixes a latent bug where covers served from non-TLS hosts could never download (unconditional http→https rewrite).
- [#428](https://github.com/guycorbaz/mybibli/issues/428) — **Label-printing helper.** /catalog shows the highest V-code and L-code already in use (trash included — a printed sticker is never reissued), so fresh label sheets start after them.

## v1.11.0 — production-log review bundle *(shipped)*

A 4-issue minor on v1.10.0 (shipped 2026-07-11), driven end-to-end by the 2026-07-10 production-log review. One additive settings migration (seeds the bulk-refetch delay row); applies automatically — no operator action.

- [#418](https://github.com/guycorbaz/mybibli/issues/418) — **Sessions survive a tablet screen-lock.** The session cookie is now persistent (lifetime = the inactivity timeout) instead of a browser-session cookie, so iPads that discard session cookies on lock no longer log the librarian out mid-cataloguing. The inactivity timeout is admin-configurable in hours (1–720, default 4) under a new /admin > System > Sessions section.
- [#419](https://github.com/guycorbaz/mybibli/issues/419) — **Bulk cover-refetch actually recovers covers.** The *Re-fetch missing covers* action paces its requests (new `bulk_refetch_delay_ms` setting, default 1 s/title), retries 429/503-throttled lookups with 5 s → 20 s back-off (new typed 503 signal end-to-end through the provider chain), and reports a completion summary on the Health tab — covers recovered / provider errors / no cover available. Two prod runs over ~113 titles had previously tripped Google Books' 503 burst-throttling and silently recovered ~0.
- [#416](https://github.com/guycorbaz/mybibli/issues/416) — **Daily auto-purge unblocked.** Orphan `sessions` rows referencing a >30-day-soft-deleted user (any path outside the story 8-3 deactivation handler: seed state, direct SQL) blocked the user hard-purge forever via the RESTRICT FK — a daily ERROR since 2026-06-20. The purge now wipes those rows in the same transaction; the counts surface in the audit payload.
- [#417](https://github.com/guycorbaz/mybibli/issues/417) — **Log-noise fix.** The dashboard Gaps chips (`uncategorized` / `no_volumes` / `no_cover`) are valid search-side filters; the indicator-filter parser now ignores them silently instead of WARN-logging every click (genuinely unknown values still warn).

## v1.10.0 — undo recent scan actions *(shipped)*

A single-feature minor on v1.9.1 (shipped 2026-07-01). No migration, no operator action.

- [#9](https://github.com/guycorbaz/mybibli/issues/9) — **Undo a scan action.** When a librarian shelves a volume or activates a batch storage-location on the catalog page, the feedback message now carries an **Undo** button. Clicking it within a server-authoritative 30-second window reverses that last action: a shelving returns the volume to its previous location (or leaves it unshelved), and a batch-location activation is reverted. Only the most recent action is undoable, and undo never deletes a title or volume that was just created. Implemented via a per-session undo log in the existing `sessions.data` blob (no schema change) + a new `POST /catalog/undo` endpoint; the button is CSP-clean and CSRF-protected like every other state-changing request.

## v1.9.1 — i18n sweep + CI de-flake *(shipped)*

A 2-issue patch on v1.9.0 (shipped 2026-06-11). No migration, no operator action.

- [#403](https://github.com/guycorbaz/mybibli/issues/403) — **i18n-bundle sweep.** `inline-form.js` (modal-busy guard) and `mybibli.js` (htmx:responseError feedback) drop their hand-synced `{en, fr}` string objects and read the server-rendered `#i18n-bundle` data island — both messages localize in de/it for the first time. Completes the #386 follow-up.
- [#412](https://github.com/guycorbaz/mybibli/issues/412) — **Test de-flake.** The recent-activity boundary tests raced the second hand between two `NOW()` calls (backdate UPDATE vs count SELECT); boundary rows now carry clock-skew slack. Test-only.

## v1.9.0 — saved searches + per-provider timeouts *(shipped)*

A 4-issue feature minor on v1.8.6 (shipped 2026-06-11). One new database migration (seeds the per-provider timeout rows); applies automatically — no operator action required.

- [#367](https://github.com/guycorbaz/mybibli/issues/367) — **Saved custom searches.** A home-page search composition (free-text `q` + filter chip + sort column/direction) can be saved under a name and re-run in one click from a *Saved searches* dropdown next to the sort control; entries are renamed/deleted via UX-DR8 modals from the same dropdown. Instance-wide (single-tenant model, like the settings table) — no per-user scoping. The query-builder depth stays deferred to the v2.0 classification work (#206).
- [#396](https://github.com/guycorbaz/mybibli/issues/396) — **Per-provider metadata-timeout overrides.** The v1.7.9 scalar (`metadata_chain_per_provider_timeout_secs`) becomes the fallback default; /admin > System > Metadata Providers gains one timeout field per registered provider (`provider_timeout.<slug>` K/V rows, empty = use default, 1–60 s bounds). Resolution is hot — the chain reads the override map on every fetch. Split out of #384 during the v1.8.5 robustness sweep.
- [#406](https://github.com/guycorbaz/mybibli/issues/406) — **Admin log-level form 409 fix.** `fetch_setting_rows` omitted `log_level` (and the two #334 timeout keys) from its `IN` list, so the form re-rendered with a hardcoded version 1 and every save after the first 409'd forever. The keys are now in the list and the regression class is documented in the function contract.
- [#405](https://github.com/guycorbaz/mybibli/issues/405) — **Transport-crate log hygiene.** `combine_log_directives` prepends `hyper_util=warn,reqwest=warn,hyper=warn` to the operator's directive on both the boot path and the runtime-reload path, killing ~2 MB/day of connection-pool DEBUG chatter at global `debug`; an explicit operator directive for those crates still wins.

## Older shipped releases

v1.8.6 back to v1.2.0 — the seven themed minors ("See what you own, find it faster" → "Covers, honestly") and their patch trains — are documented release-by-release on the [GitHub releases page](https://github.com/guycorbaz/mybibli/releases) and in chapter 8 of the user manual. This file only keeps the current minor and its immediate predecessors.

## v2.0.0 candidate — "Classification, reinvented"

The only currently-imagined breaking change. May land on a minor if a
backwards-compatible path is found.

- [#206](https://github.com/guycorbaz/mybibli/issues/206) — Split `genre` from auto-fetched metadata; introduce a "classification" surface combining Dewey + manual genre, with a migration that preserves existing data.

## Parking lot — no scheduled version

Work that is tracked but not slotted lives in the
[issue tracker](https://github.com/guycorbaz/mybibli/issues) under
`type:change-request`, `type:code-review-finding` and
`type:known-failure` (Foundation Rule 11 — GitHub Issues is the single
source of truth, and this file deliberately keeps no second copy of it).
Such items are picked up opportunistically when a related area is being
worked on, or rolled into a v1.x release if they happen to fit a theme.

*The parking lot is currently empty.* The eleven findings this section
used to list — #145 to #152, #202, #216, #217, #220, #389 — have all
been closed.

## Past releases

The shipped history is documented release-by-release at
[github.com/guycorbaz/mybibli/releases](https://github.com/guycorbaz/mybibli/releases)
and in chapter 8 ("Upgrade & migration") of the user manual under
`docs/manual/{en,fr}/`. The website's [roadmap page](https://guycorbaz.github.io/mybibli/roadmap.html)
also tells the story in a more digestible form.
