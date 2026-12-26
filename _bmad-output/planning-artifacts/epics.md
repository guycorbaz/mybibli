---
stepsCompleted: [1, 2, 3]
epic11StepsCompleted: [1, 2, 3, 4]
inputDocuments: [prd.md, architecture.md, ux-design-specification.md]
---

# mybibli - Epic Breakdown

## Changelog

- **2026-11-26** — Added **Epic 20: Daily-use fixes for the wish list, series and locations** (#714, #715, #716, #524, #700 visible part), with new requirements FR183–FR185 and UX-DR47. Decided by the project lead on 2026-11-26 from the usage feedback of 2026-11-25; ships together with Epic 19 as v1.29.0.
- **2026-11-18** — Added **Epic 19: Fewer bugs, and built-in backup** (#698, #685, #499, #554, #528, #674, #663 items 1–3, #541, #519, #689, #538, #708, #657, #658), with new requirements FR178–FR182, NFR49 and UX-DR45–UX-DR46. Decided by the project lead on 2026-11-18, after the v1.28.1 patch and its retrospective: one user feature (built-in backup and restore) and fewer bugs — both fixing open ones and producing fewer. Ships as v1.29.0.
- **2026-11-11** — Added **Epic 18: Maintenance** (#506, #599, #526, #681), with no new requirement and no new feature: two dependency updates, two fixes and the rmcp upgrade. Decided by the project lead on 2026-11-11 after a review of the dependency versions; ships as v1.28.0. Built-in backup (#657, #658, #663, #679) moves to Epic 19; the larger dependency upgrades (sqlx 0.9, rust-i18n 4, askama 0.16, reqwest 0.13, …) get their own epic later; htmx 4 waits until early 2027; the database engine question is on hold.
- **2026-11-04** — Added **Epic 15: The agent's next tasks** (#564, #590, #614, #602), with new requirements FR161–FR166 and UX-DR40–UX-DR41. Decided by the project lead on 2026-11-04; ships as v1.25.0.
- **2026-11-09** — Added **Epic 17: Everyday entry** (#651, #652, #565, #643 items 1–2, #653, #656), with new requirements FR172–FR177 and UX-DR43–UX-DR44. Decided by the project lead on 2026-11-09 from the usage notes of the first comics sessions; ships as v1.27.0. The comics shelving plan (#655) gets its own epic later.
- **2026-11-06** — Added **Epic 16: What real use showed** (#597, #630, #639, #587, #638, #637), with new requirements FR167–FR171 and UX-DR42. Decided by the project lead the same day, after reading the v1.25.0 production logs and a first agent session on values.
- **2026-11-04** — Added **Epic 14: The sidebar** (#547), with new requirements UX-DR38–UX-DR39. Decided by the project lead on 2026-11-04 from the interactive mock-up `ux-sidebar-mockup.html`; ships as v1.24.0. Agent purchase price / value (#564) stays Epic 15; the instance time zone (#602) is a small story at the next planning.
- **2026-11-03** — Added **Epic 13: Cataloguing for real** (#574, #576–#586, #588), with new requirements FR153–FR160 and UX-DR36–UX-DR37. Decided by the project lead on 2026-11-03, after the first mass entry session and the agent session that enriched the comics; ships as v1.23.0. The sidebar (#547) moves to Epic 14, agent purchase price / value (#564) to Epic 15.
- **2026-10-30** — Added **Epic 12: Proposals, after a first real use** (#502, #542, #560, #561, #563), with new requirements FR148–FR152 (FR149 refines FR140, FR152 extends FR132) and UX-DR35. Decided by the project lead on 2026-10-30, after the first production agent session; ships as v1.22.0 together with the #558 fix already on `main`. The sidebar (#547) is planned as Epic 13; the base path (#492) comes later.
- **2026-10-27** — Added **Epic 11: An AI assistant proposes, the librarian decides** (MCP server #493 + fixes #494–#497), with new requirements FR122–FR147, NFR42–NFR48, AR27–AR31, UX-DR31–UX-DR34. Decided in the party-mode session of 2026-10-27. Epic 10 retro action A5 ("no more Epic N+1") is deliberately reversed for this epic.
- **2026-04-13** — Inserted new **Epic 6: Pipeline CI/CD et fiabilité** between Epic 5 closure and original Epic 6. Renumbered: original Epic 6 (Accès multi-rôle & Sécurité) → Epic 7; original Epic 7 (Administration & Configuration) → Epic 8; original Epic 8 (Polish UX & Accessibilité) → Epic 9. Historical documents (old story files, old retros, readiness report) updated in the same pass for consistency. FR assignments did not change — only the epic labels that hold them.

## Overview

This document provides the complete epic and story breakdown for mybibli, decomposing the requirements from the PRD, UX Design, and Architecture into implementable stories.

## Requirements Inventory

### Functional Requirements

- FR1: Librarian can scan a barcode (ISBN, UPC, ISSN) via USB barcode scanner into a single input field
- FR2: System can auto-detect the type of scanned code by prefix (978/979 → ISBN, 977 → ISSN, V → volume, L → location, other → UPC/unknown)
- FR3: System can create a new title from a scanned ISBN/UPC/ISSN and queue asynchronous metadata retrieval
- FR4: Librarian can scan a volume label to create a physical volume and attach it to the current title
- FR5: System can validate volume label uniqueness at scan time and reject duplicates
- FR6: When scanning an ISBN already in the database, system can open the existing title page instead of creating a duplicate
- FR7: Librarian can explicitly add a new physical volume to an existing title ("New volume" action)
- FR8: Librarian can create a title manually without a barcode (no-ISBN path)
- FR9: Librarian can specify the media type when a scanned code is not auto-detected (e.g., confirm UPC is a CD)
- FR10: System can maintain autofocus on the scan input field after every server interaction
- FR11: System can retrieve title metadata from multiple external APIs (Open Library, Google Books, BnF, BDGest, Comic Vine, MusicBrainz, TMDb, OMDb)
- FR12: System can execute a fallback chain across metadata providers when the primary source returns no result
- FR13: System can fetch metadata asynchronously in a background queue while the user continues scanning
- FR14: System can retrieve and store cover images from metadata providers
- FR15: System can resize cover images to a maximum width for efficient storage
- FR16: Librarian can re-download metadata for a title on demand
- FR17: System can detect manually edited fields and prompt for per-field confirmation before overwriting during re-download
- FR18: Librarian can manually edit all metadata fields on a title
- FR19: System can skip metadata providers whose API keys are not configured
- FR20: Any user can search titles as-you-type across title, subtitle, description, and contributor name
- FR21: Any user can filter search results by genre and volume state
- FR22: Any user can navigate between linked entities (title → volumes, contributor → titles, series → volumes, location → contents)
- FR23: Any user can paginate through result lists using classic pagination
- FR24: Any user can view the contents of a storage location sorted by title, author, genre, or Dewey code
- FR25: Librarian can assign a storage location to a volume by scanning the location label
- FR26: System can track volume status (not shelved, shelved, on loan)
- FR27: System can display the current location path for each volume (e.g., "Salon → Bibliothèque 1 → Étagère 3")
- FR28: Librarian can set a volume's condition/state from a configurable list
- FR29: Librarian can add an edition comment to a volume (pocket, hardcover, collector, etc.)
- FR30: System can validate and register volume identifiers (V0001–V9999) scanned from pre-printed labels
- FR31: System can validate and register location identifiers (L0001–L9999) scanned from pre-printed labels
- FR32: Admin can create, edit, and delete storage locations in a tree hierarchy of variable depth
- FR33: Admin can configure location node types (room, bookcase, shelf, box, etc.)
- FR34: System can prevent deletion of locations that contain volumes
- FR35: System can assign a "not shelved" status to volumes without a location
- FR36: Librarian can create a series (name, type open/closed, total volume count for closed series)
- FR37: Librarian can assign a title to a series with a position number
- FR38: System can detect and display missing volumes in a series (gap detection)
- FR39: System can display a series overview with owned volumes and gaps visually distinguished
- FR40: Librarian can register a BD omnibus as a special volume covering multiple positions in a series
- FR41: Librarian can create a borrower with full contact details (name, address, email, phone)
- FR42: Librarian can search borrowers with autocomplete
- FR43: Librarian can record a loan (associate a volume with a borrower and date)
- FR44: System can prevent loaning a volume whose state is flagged as not loanable
- FR45: Librarian can record a loan return and restore the volume's previous storage location
- FR46: System can display all current loans on a dedicated loans page
- FR47: Librarian can scan a volume label on the loans page to find and highlight that loan
- FR48: System can calculate loan duration and highlight overdue loans based on a configurable threshold
- FR49: System can prevent deletion of a volume that is currently on loan
- FR50: System can prevent deletion of a borrower with active loans
- FR51: System can create and manage contributors as unique entities (one record per person)
- FR52: System can associate contributors with titles via roles (author, director, composer, performer, illustrator, screenwriter, colorist, translator, etc.)
- FR53: System can assign multiple roles to the same contributor on the same title
- FR54: System can prevent deletion of a contributor referenced by any title
- FR55: Any user can view global collection statistics (title count, volume count, loan count)
- FR56: Any user can view recent additions
- FR57: Any user can view collection statistics by genre
- FR58: Librarian can view actionable indicators with counts (unshelved volumes, overdue loans, series with gaps, recent cataloged, recent returns)
- FR59: Any user can see loan status on volume details ("on loan" without borrower name for anonymous, full details for Librarian/Admin)
- FR60: System can display a dynamic scan feedback list showing recent scan results
- FR61: System can auto-dismiss successful and informational scan entries (fade starts at 10 seconds, entry removed at 20 seconds). Warning and error entries persist until dismissed or resolved. Timing is hardcoded in v1, not admin-configurable
- FR62: System can persist error entries in the feedback list with clickable error details
- FR63: System can play configurable audio feedback for distinct scan outcomes (title found, volume created, error, existing ISBN)
- FR64: Dashboard can display a count of titles with unresolved metadata errors
- FR65: Any user can browse, search, and view the catalog without authentication
- FR66: Librarian can authenticate to access cataloging, loan, and editing capabilities
- FR67: Admin can authenticate to access system configuration and user management
- FR68: Admin can create, edit, and deactivate user accounts with role assignment (Librarian, Admin)
- FR69: System can maintain user sessions with two expiry mechanisms: (1) session expires when the browser closes, and (2) session expires after a configurable inactivity timeout (default 4 hours). A Toast notification warns the user 5 minutes before inactivity expiry with a "Stay connected" option
- FR70: Admin can configure the list of genres
- FR71: Admin can configure volume states with a loanable/not-loanable flag per state
- FR72: Admin can configure contributor roles
- FR73: Admin can configure storage location node types
- FR74: Admin can configure the overdue loan threshold (in days)
- FR75: Admin can configure API keys for metadata providers
- FR76: System can display a health page showing application version, MariaDB version, disk usage, entity counts, and API provider status
- FR77: Any user can switch the UI language between French and English
- FR78: Any user can toggle between light and dark display modes
- FR79: System can detect the user's system preference for color scheme and apply it by default
- FR80: System can prevent permanent deletion (from Trash) of any entity that is still referenced by active (non-deleted) entities
- FR81: System can preserve a title when its last physical volume is deleted
- FR82: System can enforce optimistic locking to prevent concurrent edit conflicts
- FR83: System can display contextual help on form fields and interactive elements (tooltips, help icons, placeholder text)
- FR84: System can support keyboard shortcuts for common actions during scan workflows (submit, cancel, navigate)
- FR85: System can operate in fully manual mode when no metadata API keys are configured
- FR86: System can automatically create the database schema on first launch
- FR87: System can present a first-launch setup wizard to create the initial admin account
- FR88: System can display a fixed-size placeholder with media-type icon while cover images are loading
- FR89: Librarian can view all active loans for a specific borrower from the borrower's detail page
- FR90: System can display volume count and status summary on the title detail page
- FR91: System can initialize default reference data (genres, volume states, contributor roles) on first launch
- FR92: Librarian can assign a media type to a title
- FR93: System can adapt title form fields based on the assigned media type
- FR94: Librarian can set and edit the language of a title (pre-filled by metadata API)
- FR95: Any user can view a list of all series with their completion status (owned/total, gap count)
- FR96: Any user can search for a volume by its label identifier (e.g., V0042) in the global search
- FR97: Librarian can edit contributor details (name, biography)
- FR98: Librarian can edit borrower contact details
- FR99: Librarian can edit series details (name, type, total count)
- FR100: System can prevent deletion of a genre, volume state, or contributor role that is currently assigned to any title or volume
- FR101: Librarian can assign a genre to a title from the configurable genre list
- FR102: System can complete the scan-to-catalog and scan-to-shelve workflows on a dedicated /catalog page without page navigation
- FR103: System can validate ISBN/ISSN checksums client-side before server submission and display immediate feedback on invalid codes
- FR104: System can reject already-assigned V/L labels at scan time with specific details
- FR105: System can display a current title banner on /catalog showing which title volumes are being attached to
- FR106: System can provide a dedicated cataloging page (/catalog) separate from the home page
- FR107: Librarian can navigate to /catalog via a global keyboard shortcut from any page
- FR108: System can display a session counter on /catalog showing items cataloged this session
- FR109: System can soft-delete all entity types — deleted items become invisible in all views but are retained for 30 days
- FR110: Admin can view all soft-deleted items on a Trash page (/admin → Trash tab)
- FR111: Admin can restore soft-deleted items, with conflict detection if associations have changed during deletion period
- FR112: Admin can permanently delete items from Trash (modal confirmation, irreversible)
- FR113: System can auto-purge soft-deleted items older than 30 days at application startup or daily check
- FR114: Any user can view a "Similar titles" section on the title detail page showing up to 8 related titles. Priority: same series > same author > same genre+decade
- FR115: Any user can toggle between list and grid browse display modes, with preference persisted per user
- FR116: Admin can generate a barcode display for any storage location (Code 128), printable or saveable as image
- FR117: System can permanently retire L-codes after location deletion (never recycled)
- FR118: Librarian can add a Dewey code to a title (optional field, pre-filled by BnF API)
- FR119: Admin can delete a borrower from /borrowers page (blocked if active loans, modal confirmation)
- FR120: Admin page can be organized as 5 tabs: Health, Users, Reference Data, Trash, System
- FR121: Setup wizard steps can be idempotent — if interrupted and resumed, each step detects existing data
- FR122: Scanning or typing a valid ISBN-10 (including an `X` check digit) is recognised as an ISBN and converted to ISBN-13 before the duplicate check and the metadata lookup (#497)
- FR123: The Library of Congress provider retrieves metadata through SRU / MARCXML; a Cloudflare challenge response is logged as such, distinct from a plain HTTP error (#495)
- FR124: The "Recent additions" fold indicator on the home page reflects the open / closed state of the section, including a state restored on load (#494)
- FR125: The main navigation bar stays visible whatever the scroll position (#496)
- FR126: Admin can create an API key with scope `propose` — read everything, create proposals, no direct write
- FR127: A local AI agent can connect to mybibli's MCP endpoint (`/api/mcp`) with an API key
- FR128: The agent can read the catalog: search titles, volumes and contributors; read a title's detail
- FR129: The agent can read series (positions, omnibus flags, gaps, expected tomes), the titles without a cover, and the titles with incomplete metadata
- FR130: The agent can propose creating a series: name, type, total tome count, existing titles with position and omnibus flag, expected tomes the library does not own
- FR131: The agent can propose attaching existing titles to an existing series, with expected tomes
- FR132: The agent can propose completing a title's metadata
- FR133: The agent can propose a cover for a title, with or without an existing cover, by uploading the image bytes
- FR134: Every proposal carries mandatory sources (URLs) and records the API key that filed it
- FR135: The agent can read its own past proposals and their status, including rejected ones
- FR136: A rejected proposal cannot be resubmitted before an admin-configurable delay (default 90 days)
- FR137: Librarian and Admin can list pending proposals and open a proposal's detail; sources open in a new tab; a proposed cover is shown next to the current one
- FR138: Librarian and Admin can accept or reject a proposal
- FR139: Librarian and Admin can edit a proposal before accepting it (series name, type, total count; positions and omnibus flags; proposed metadata values; expected tomes) and remove individual lines
- FR140: Accepting a proposal whose target entities changed since it was filed is refused, and the proposal is marked stale
- FR141: A series stores its expected tomes (title, ISBN, position) and shows them on its detail page
- FR142: From a series' detail page, an expected tome can be added to the wishlist
- FR143: The proposals page is reachable from a navigation entry carrying a pending-count badge and from a dashboard indicator
- FR144: Fields written by accepting a proposal are marked as manually edited, so a later automatic metadata re-fetch does not overwrite them (same protection as #232)
- FR145: When a title whose ISBN matches an expected tome is cataloged, it is attached to the series at that position and the expected tome is settled (same mechanism as the wishlist auto-link, CR #242)
- FR146: Accepting or rejecting a proposal records who decided and when
- FR147: Librarian can add, edit and delete expected tomes by hand from a series' detail page
- FR148: An ISBN typed in its printed form — with hyphens or spaces, ISBN-10 or ISBN-13 — is recognised at scan and in search like the bare digits
- FR149: Staleness is judged per field (refines FR140): accepting a proposal is refused, and the proposal marked stale, only when something the proposal touches changed since it was filed — for a metadata proposal its proposed fields and contributors, for a cover proposal the cover; series proposals keep their current rules
- FR150: The MCP agent is told which metadata providers mybibli queries for each media type, worded so that a provider that found nothing at the last lookup is a lower priority, not an exclusion — its records may have improved since
- FR151: Each row of the proposals list leads unmistakably to the proposal, and shows what is proposed at a glance (fields for a metadata proposal, a thumbnail for a cover proposal)
- FR152: The agent can propose a correction of a title's main title (extends FR132): spelling, punctuation, capitalisation, or the real title of a record that only carries its ISBN
- FR153: Titles and volumes show when they were added (and last modified); search and browse sort and filter by date added — a title counts as added when one of its volumes was — and the MCP agent reads the same dates and filters by them
- FR154: Librarian can move a volume to another title; its label, location, loans and history follow it
- FR155: Librarian can mark a title or a volume as an anomaly with a reason, find marked records in one list, and clear a mark by hand
- FR156: The MCP agent can propose an anomaly mark on a title or a volume (extends FR130–FR132); the librarian accepts or rejects it
- FR157: The tome number is shown and edited as the title's own (the series position, several for an omnibus); a tome marker is never left in the title text
- FR158: A title not yet in a series keeps a detected tome number as a hint that pre-fills the position when a series is attached
- FR159: The MCP agent can propose attaching an owned title at a position the series already expects; accepting it settles the expected tome
- FR160: Every list of volumes shows each location as its full path
- FR161: The instance has a time zone (Admin → System, default `Europe/Zurich`) used for every date shown in the web interface and for web date inputs (day bounds converted to UTC); the API and the MCP server keep UTC ISO 8601
- FR162: An Admin can create, edit, deactivate and delete MCP skills — named Markdown instructions with a one-line description — from an Admin tab
- FR163: An MCP agent reaches the active skills both as MCP prompts (listed and fetched by the client) and by itself (listed in the `initialize` instructions, body through a read-only `get_skill` tool)
- FR164: An MCP agent can propose to modify an existing series — name, open/closed type, total number of tomes, removal of expected tomes — reviewed like the other proposals; a total lower than an owned or expected position is refused, naming the positions in the way
- FR165: An MCP agent can propose a volume's current value (amount in the default currency, with its sources and date) and, when the purchase price is missing, the list price at publication as a stand-in clearly labelled as such; accepted amounts count as hand-set
- FR166: The collection value statistics show how much of the collection the total covers (volumes valued, share) and how old its estimates are
- FR167: The volume page shows the volume's purchase price and estimated current value (with its date)
- FR168: An MCP agent can propose a purchase price without a current value when it is empty, and can propose replacing an existing one only when it matches a listed inconsistent shape; a librarian decides
- FR169: An MCP agent can upload a cover image as a file, outside the JSON-RPC call, then reference the upload in its cover proposal, and learns the SHA-256 and dimensions of what was received
- FR170: A scanned all-digit code that is not a known valid barcode shape produces a warning the librarian must confirm before a title is created; stored codes are never rewritten
- FR171: A background metadata retry that fails because the database pool timed out is logged as a warning, not as an error
- FR172: A V-code typed or scanned with a lowercase `v` is accepted as that V-code; a code close to a V-code but of another shape is refused with a message naming the expected shape (`V` + 4 digits)
- FR173: From a title's page, a librarian can add a volume to that title by typing or scanning its V-code, without scanning the ISBN again
- FR174: Every form that takes an ISBN (manual title creation, title edit, wish list, scan and search) applies one rule: separators and an `ISBN` prefix removed, ISBN-10 converted to ISBN-13, checksum checked; titles already stored with separators are repaired once
- FR175: A UPC typed in the manual title form or the title edit form gets the same irregular-code warning as a scanned one; a 12-digit code with a wrong check digit is refused with its specific message whichever path created it
- FR176: A librarian can find a title by its id from the search field, and the id is shown on the title page
- FR177: mybibli ships default MCP skills, inserted inactive once per database and never over a skill the admin holds under the same name; the first ones guide the agent through tidying comics (covers, series creation, series attachment, title spelling)
- FR178: An Admin sees on the Health tab, without reading the logs, how often the instance met slow database statements, connection-pool timeouts and refused requests (CSRF, API key), since start and over the last 24 hours, with the most frequent client addresses
- FR179: mybibli writes complete backups (database and covers) into a `backups/` folder mounted next to `docker-compose.yml`, on an interval an Admin sets in Admin → System, and skips a backup when nothing changed since the previous one; each backup carries a checksum, the instance id and the mybibli version / migration level, and is a standard dump that can be loaded outside the instance (the Rule #20 corpus)
- FR180: Backups rotate — hourly ones kept 24 hours, then the last of each day (instance time zone) kept 14 days — and rotation deletes only backups this instance wrote; a backup from another instance is kept until it has been restored; when the folder is not mounted, mybibli writes no backup, keeps running and warns on the Health tab
- FR181: An Admin restores a backup present in the folder from the admin page: the checksum is verified before anything is touched, a safety backup of the current state is written first, the application refuses other requests during the restore and logs every user out afterwards; a backup from a newer version is refused, an older one is upgraded by the migrations
- FR182: An Admin finds and repairs cover / database mismatches — cover files no title owns (live or in the Trash) are deleted, titles pointing to a missing local file have their cover cleared and a re-download queued — after reviewing the list and confirming
- FR183: A librarian can remove a wish list entry that is no longer wanted, apart from marking it bought; each action has its own confirmation and its own audit record
- FR184: A librarian can send a missing position of a series to the wish list from the series grid; the expected tome and the wish list entry are recorded together
- FR185: A librarian can give a storage location an optional description (where to find it), shown on the location page and returned by the API

### NonFunctional Requirements

- NFR1: As-you-type search must return results within 500 ms with 10,000 titles
- NFR2: Scan input prefix detection must be immediate (client-side, no server round-trip)
- NFR3: Server response to a scan action must complete within 500 ms
- NFR4: Page navigation between views must complete within 500 ms
- NFR5: Initial page load must complete within 1 second on local network
- NFR6: Background metadata fetch must complete within 5 seconds per API source
- NFR7: Container startup (docker start to HTTP 200) must complete within 10 seconds
- NFR8: System must support 3–4 concurrent users without exceeding response time targets
- NFR9: User passwords must be hashed using Argon2 before storage
- NFR10: Session tokens must be cryptographically random (minimum 256-bit), HttpOnly, SameSite=Strict cookies
- NFR11: Anonymous users must not access borrower personal data
- NFR12: All write operations must require Librarian or Admin authentication
- NFR13: Admin-only operations must be inaccessible to Librarian role
- NFR14: API keys must be stored as environment variables, never in database or code
- NFR15: Content Security Policy headers must prevent XSS attacks (strict, no unsafe-inline)
- NFR16: Each metadata provider must be an independent, interchangeable module
- NFR17: Metadata fallback chain must continue to next provider on failure/timeout
- NFR18: API rate limits must be respected (Google Books: 1,000/day, MusicBrainz: 1 req/sec)
- NFR19: System must remain fully functional when all external APIs are unavailable
- NFR20: Failed metadata fetches must be logged and surfaced without blocking cataloging
- NFR21: All data must be durable across application restarts and container recreation
- NFR22: Optimistic locking must prevent silent data overwrites
- NFR23: Database migrations must be applied automatically on startup
- NFR24: Cover image storage path must be configurable via Docker volume
- NFR25: Application must reconnect to MariaDB within 30 seconds using exponential backoff (max 5 retries)
- NFR26: All functions must have unit tests (DRY principle)
- NFR27: All features must have Playwright end-to-end tests
- NFR28: Code, comments, variable names, and commit messages must be in English
- NFR29: Architecture must support adding new metadata providers without modifying existing code
- NFR30: Database schema changes must use versioned migration files
- NFR31: Application must log all significant events to stdout in structured JSON format
- NFR32: Docker image size must not exceed 100 MB. Cover images must average < 100 KB
- NFR33: Audio feedback must play within 100 ms of the triggering scan event
- NFR34: Total static assets (CSS + JS) must not exceed 500 KB uncompressed
- NFR35: Runtime memory must not exceed 100 MB under normal operation
- NFR36: System must cache metadata lookups for 24 hours, invalidated on manual re-download
- NFR37: All user data must remain on local network — no telemetry, no cloud sync
- NFR38: All error messages must be i18n keys with human-written FR/EN translations. Pattern: "What happened → Why → What you can do"
- NFR39: All list views must display 25 items per page (fixed in v1)
- NFR40: Metadata fetch must use configurable global timeout (default 30s), parallel execution, never block scan loop
- NFR41: Reference data (genres, states, roles) not translated in v1
- NFR42: The MCP endpoint implements the standard streamable HTTP transport, accepts protocol revisions `2025-11-25` (with `initialize`) and `2026-07-28` (stateless), carries no client-specific behaviour, and is checked with the official MCP Inspector
- NFR43: The MCP endpoint validates `Origin` and `Host` explicitly (DNS-rebinding protection); it is meant for LAN use only, never exposed to the Internet
- NFR44: The `propose` scope cannot cause any direct catalog write; the `read` scope cannot create proposals
- NFR45: Proposed covers obey the same decode and size bounds as a manual upload (#479) and stay in a staging area until accepted; the maximum request body size on `/api/mcp` is set explicitly and consistently with those bounds (base64 inflates an image by about a third)
- NFR46: `rmcp` is pinned to `=3.8.0` and confined to `src/mcp/`; it is upgraded only for a security advisory or at the pre-release checkpoint
- NFR47: Everything an agent submits is untrusted data: source URLs are accepted only with an `http` or `https` scheme and validated at filing time; proposed values are never rendered as HTML
- NFR48: Staged covers are purged when their proposal is decided (accepted covers are moved, the others deleted) and when a proposal goes stale or its API key is revoked, reusing the auto-purge mechanism of story 8-7
- NFR49: A backup holds password hashes, API-key hashes and provider keys: it is written with owner-only permissions, never inside the container's writable layer, and a round-trip test (back up → wipe → restore → compare) runs in CI before every release

### Additional Requirements

**From Architecture Document:**

- AR1: Custom project initialization (cargo new, no starter template). Full project structure with 60+ files defined
- AR2: Multi-stage Docker build: Stage 1 Rust binary (musl), Stage 2 runtime (alpine + binary + CSS + static)
- AR3: Tailwind v4 CSS pre-generated in CI, not in Docker build. Output.css committed or built as CI artifact
- AR4: SQLx offline mode: .sqlx/ directory committed to git. `cargo sqlx prepare` after every query change
- AR5: MariaDB utf8mb4 mandatory: `--character-set-server=utf8mb4 --collation-server=utf8mb4_unicode_ci` + `?charset=utf8mb4` in connection URL
- AR6: Askama + askama_axum for compile-time template rendering with Axum IntoResponse integration
- AR7: Spawn-and-track metadata pattern: Tokio::spawn per scan, results tracked in `pending_metadata_updates` table, delivered via PendingUpdates middleware as OOB swaps on next HTMX request
- AR8: HtmxResponse struct for composing main fragment + OOB swap fragments in a single HTTP response
- AR9: AppSettings loaded from MariaDB `settings` table into Arc<RwLock> cache. Invalidated on admin save
- AR10: Adjacency list with CTE recursive queries for storage location tree (parent_id pattern)
- AR11: Cover images served via tower-http ServeDir at /covers/{title_id}.jpg. 400px max, JPEG 80%
- AR12: Mock metadata server in docker-compose.test.yml for deterministic Playwright tests without real API calls
- AR13: Session storage in MariaDB `sessions` table with token, user_id, data JSON, last_activity timestamp
- AR14: Metadata cache in MariaDB `metadata_cache` table (code, response JSON, fetched_at). 24h TTL
- AR15: Error response pipeline: AppError enum → HTMX-aware rendering (FeedbackEntry on /catalog, inline on forms, StatusMessage on pages)
- AR16: Middleware stack order: Logging → Auth → [Handler] → PendingUpdates → CSP
- AR17: active_*/deleted_*/no-prefix query naming convention for soft-delete filtering
- AR18: All entity URLs use auto-increment integer IDs (no slugs, no UUIDs)
- AR19: Language toggle = full page reload (not HTMX swap) to preserve JavaScript state
- AR20: CI pipeline: 2 jobs (Build+Test with cargo, E2E with Docker+Playwright)
- AR21: x86_64 target platform. ARM Synology not tested in v1
- AR22: ISBN/codes stored as digits only (no dashes). V-codes and L-codes as CHAR(5)
- AR23: Loan lifecycle: row-based with returned_at (NULL = active, NOT NULL = returned)
- AR24: Database common columns: id BIGINT PK, created_at, updated_at, deleted_at, version INT
- AR25: Timestamps: MariaDB TIMESTAMP in UTC, conversion to local in templates for display
- AR26: No dotenvy crate — env vars injected by Docker, read via std::env::var()
- AR27: MCP layer in `src/mcp/`: tools are thin adapters over `services/`; no `rmcp` or JSON-RPC type crosses the tool interface, so a hand-written transport can replace `rmcp` behind the same interface
- AR28: The MCP endpoint is mounted at `/api/mcp` and inherits the existing CSRF short-circuit on `/api/*` (`src/middleware/csrf.rs`); the frozen exempt-route allowlist is unchanged
- AR29: New tables `proposals`, `proposal_items` (carrying the target entity's `version` at filing time, for staleness detection) and `series_expected_tomes`, plus a cover staging directory; all tables follow AR24
- AR30: The resubmission delay is a K/V row of the `settings` table (story 8-5 pattern), editable in Admin → System
- AR31: For a future re-examination of the MCP SDK choice, stories 11.6 and 11.22 and the Epic 11 retrospective record: crates added, build-time and binary-size deltas, integration friction with Axum 0.8 and the middleware stack, and the cost of any major upgrade

### UX Design Requirements

- UX-DR1: Implement ScanField component with collapsed/expanded modes, prefix detection, autofocus dual mechanism (hx-on::after-settle + focusout fallback), 3 variants (catalog, loans, home search)
- UX-DR2: Implement FeedbackEntry component with 4 color variants (success/info/warning/error), skeleton loading state, fade lifecycle (10s+10s via single setInterval), Cancel button on last resolved entry (implicit commit pattern), positional stability rule
- UX-DR3: Implement CatalogToolbar compound component: current title banner + active location line + UPC session type + session counter
- UX-DR4: Implement FilterTag dual-state component: clickable dashboard tag (pill with count) → active filter badge (pill with ✕). Single active filter at a time. Zero-count tags hidden
- UX-DR5: Implement DataTable component with sortable columns (▲/▼), responsive column hiding per breakpoint, clickable rows, classic pagination (25 fixed), HTMX tbody swap. LoanRow variant with scan-to-highlight (1s amber flash) and duration color coding
- UX-DR6: Implement NavigationBar with role-based link visibility (Anonymous/Librarian/Admin), active page indicator, theme toggle (sun/moon), language toggle (FR/EN → full page reload), hamburger menu on tablet/mobile with scanner burst auto-close
- UX-DR7: Implement AdminTabs (5 tabs: Health, Users, Reference Data, Trash with badge, System) with horizontal tab bar, HTMX tab panel swap, URL parameter persistence
- UX-DR8: Implement Modal component for destructive confirmations only (never during scan loop). Focus trap, Escape to close, scanner guard (tabindex=-1 on background). Variants: Delete, Delete Forever, Remove, Warning
- UX-DR9: Implement AutocompleteDropdown with type-ahead search (150ms debounce, min 1 char), match highlighting, "Create new" inline option, server caps at 20 results
- UX-DR10: Implement Cover component with 3 states: loading (shimmer in 2:3 container), missing (media-type SVG placeholder), loaded (img with object-fit cover). 4 size variants (thumbnail 40×60, card 120×180, detail 200×300, grid 150×225). Dark mode light shadow. Lazy loading below fold
- UX-DR11: Implement LocationBreadcrumb with clickable segments, truncation on mobile ("... → Parent → Current"), inline variant for feedback entries
- UX-DR12: Implement LocationTree with collapsible nodes, recursive volume counts, action buttons (add child, generate barcode, edit), keyboard navigation (arrow keys)
- UX-DR13: Implement StatusMessage for empty states (encouraging tone, role-aware action buttons) and connection lost overlay (aria-live assertive)
- UX-DR14: Implement Toast for session expiry warning (slide down, "Stay connected" + dismiss, 5 min before timeout)
- UX-DR15: Implement VolumeBadge status indicator (4 variants: shelved/green, on loan/blue, not shelved/amber, overdue/red) with color + icon + text triple channel
- UX-DR16: Implement SeriesGapGrid with filled/missing squares, hover tooltips, diagonal hatch pattern for colorblind accessibility, clickable filled squares → title detail. 8 per row desktop, 4 tablet
- UX-DR17: Implement TitleCard in list mode (cover left + info right) and grid mode (cover top + info bottom + hover overlay with media icon + count + badge). Touch: first tap overlay, second tap navigate
- UX-DR18: Implement BrowseToggle (list/grid radiogroup) with preference persistence
- UX-DR19: Implement BarcodeDisplay for Code 128 location labels: inline SVG (server-generated via barcoders crate) + L-code text + full path. @media print stylesheet (white bg, hide nav)
- UX-DR20: Implement SetupWizard with 4-step progress indicator (dots), Previous/Next navigation, data persistence per step (idempotent on resume), "Complete setup" on last step
- UX-DR21: Implement InlineForm for reference data CRUD (genres, states, roles): add/rename/delete inline, Enter saves, Escape cancels, loanable checkbox toggle with warning modal if active loans
- UX-DR22: Implement MediaTypeSelector inline button group for UPC disambiguation (6 media types with icons), session memory for last choice
- UX-DR23: Implement ContributorList: full variant (all contributors with roles, clickable names) and compact variant (primary contributor only)
- UX-DR24: Design token system via Tailwind v4 @theme: warm stone neutral palette, indigo primary, 4 feedback colors (green/blue/amber/red) with light/dark variants at WCAG AA 4.5:1 contrast. System font stack. 4px base spacing. 3 breakpoints (mobile <768, tablet 768-1023, desktop ≥1024)
- UX-DR25: Implement 7 JS modules: scan-field.js (prefix detection, scanner vs typing), feedback.js (lifecycle, fade timers), audio.js (Web Audio API 4 tones), theme.js (dark/light toggle), focus.js (focus attractor dual mechanism), scanner-guard.js (modal interception), mybibli.js (entry point, init all modules)
- UX-DR26: Implement scanner detection state machine on home page: 4 states (IDLE, DETECTING, SEARCH_MODE, SCAN_PENDING) with two independent timers (scanner_burst_threshold, search_debounce_delay)
- UX-DR27: Implement HTMX error handling: htmx:responseError and htmx:sendError handlers that restore UI state, display error feedback, preserve scan field input
- UX-DR28: Implement responsive per-page layouts as specified in UX spec: /catalog feedback above scan field on tablet, hamburger scanner auto-close, etc.
- UX-DR29: Implement WCAG 2.2 AA accessibility: semantic HTML, ARIA attributes per component spec, skip link, dynamic html lang, prefers-reduced-motion, axe-core in Playwright CI
- UX-DR30: Implement Similar Titles section on /title/:id: same author > same genre+decade > same series, max 8, section absent if 0. Titles without publication year excluded from decade matching
- UX-DR31: Proposals page: list (type, target, filing date, API key label, status) and detail; sources as links with `target="_blank" rel="noopener"`; side-by-side current vs proposed values for metadata and covers; inline edit and line removal before acceptance; accept / reject through the UX-DR8 Modal (no `hx-confirm`)
- UX-DR32: Navigation entry to the proposals page with a pending-count badge; the navigation bar is not compacted; the `lg` breakpoint is checked for overflow with an admin's full link set
- UX-DR33: "Pending proposals" dashboard indicator on the home page, following the existing home-indicator pattern
- UX-DR34: Series detail lists expected tomes among the positions, each with an "Add to wishlist" action
- UX-DR35: Proposals list row: one obvious link into the proposal, the catalog link secondary and labelled; a proposed-cover thumbnail and the list of proposed fields; keyboard- and screen-reader-accessible, mobile card mode included
- UX-DR36: Move a volume: a "Move to another title" action on the volume page opens a title search and a UX-DR8 confirmation modal naming both titles
- UX-DR37: Anomaly mark: a visible badge with its reason on title and volume pages, a mark / clear action, and an anomalies list (titles and volumes, filterable by kind), mobile card mode included
- UX-DR38: Navigation sidebar on wide screens (≥ `lg`, 1024 px): a full-height left bar, expanded (icon + label, 224 px) or collapsed (icons only, 64 px, a tooltip on hover and keyboard focus); entries grouped by thin separators (Home · Catalog, Locations, Series · Borrowers, Loans, Wish list, Labels, Proposals · Admin, per role); language, theme, logout and the collapse toggle at its foot; the Proposals badge stays a number in both states; the state is remembered per browser and starts expanded; replaces the top bar (supersedes the `xl` stopgap of UX-DR32)
- UX-DR39: Navigation drawer below `lg`: a slim top bar with the menu button and the logo opens the same navigation as an off-canvas drawer from the left over a scrim, always expanded; Escape, the scrim and a close button dismiss it; focus moves into it and back to the menu button
- UX-DR40: Admin → Skills tab (admin tab pattern): list (name, description, active, last change and author), create / edit form with a Markdown textarea, deactivate, delete through the Trash; skill text never rendered as unescaped HTML
- UX-DR41: Proposal detail for a series modification (current vs proposed name / type / total, expected tomes removed) and for a volume value (current vs proposed amount, condition, edition note, sources, "list price" label); value coverage on the value statistics page
- UX-DR42: Scan warning for an irregular code: the existing media-type choice carries a warning naming what is wrong (length, check digit), and nothing is created until the librarian chooses
- UX-DR43: Title page "Add a volume" field in the volumes section: V-code input for Librarian and above, same feedback as the catalog scan, focus kept in the field after a success for a scanner batch (Rule #21)
- UX-DR44: Title id shown on the title page; default skills marked "provided by mybibli" in Admin → Skills
- UX-DR45: Health tab: a "Production watching" panel (FR178 counters, warning colour above a threshold) and a backup status line (last backup, next one, folder missing warning)
- UX-DR46: Admin → Backups tab: the backups present in the folder with date, origin (this instance / another one), version and size; restore and cover repair go through the UX-DR8 modal with explicit confirmation
- UX-DR47: Location tree as a nested list with disclosure buttons (`aria-expanded`, `aria-controls`, a name that includes the location), native Tab order and no ARIA tree; the parent row updates when its last child is deleted

### FR Coverage Map

| FR | Epic | Brief |
|----|------|-------|
| FR1-FR10 | 1 | Scan field, prefix detection, title/volume creation, autofocus |
| FR11-FR12 | 3 | Multi-API metadata retrieval, fallback chain |
| FR13 | 1 | Async metadata queue (basic — 2 providers) |
| FR14-FR15 | 3 | Cover image retrieval, resize |
| FR16-FR19 | 3 | Re-download, per-field confirmation, manual edit, skip unconfigured APIs |
| FR20-FR23 | 1 | Search as-you-type, filters, cross-navigation, pagination |
| FR24 | 2 | Location content view sortable |
| FR25-FR31 | 2 | Shelving workflow, volume/location identifiers |
| FR32-FR35 | 2 | Storage location hierarchy CRUD |
| FR36-FR40 | 5 | Series CRUD, gap detection, omnibus |
| FR41-FR50 | 4 | Loan management (borrowers, loans, overdue, returns) |
| FR51-FR53 | 1 | Contributor management (create, roles, multi-role) |
| FR54 | 1 | Contributor deletion protection |
| FR55-FR57 | 9 | Dashboard: global stats, recent additions, genre stats |
| FR58-FR59 | 9 | Dashboard: actionable indicators, loan status visibility |
| FR60 | 1 | Dynamic scan feedback list (basic) |
| FR61-FR64 | 3 | Feedback lifecycle (fade, persist errors, audio, metadata error count) |
| FR65-FR67 | 7 | Anonymous browse, Librarian auth, Admin auth |
| FR68 | 8 | User account management |
| FR69 | 1+7 | Sessions: browser close (Epic 1), inactivity timeout + Toast (Epic 7) |
| FR70-FR76 | 8 | Admin configuration (genres, states, roles, node types, overdue threshold, API keys, health page) |
| FR77 | 7 | Language switch FR/EN |
| FR78-FR79 | 1 | Light/dark mode toggle + prefers-color-scheme (basic in Epic 1) |
| FR80 | 1 | Permanent deletion protection (foundation — soft-delete pattern) |
| FR81 | 1 | Preserve title when last volume deleted |
| FR82 | 1 | Optimistic locking |
| FR83-FR84 | 9 | Contextual help, keyboard shortcuts (complete) |
| FR85 | 3 | Manual mode without API keys |
| FR86 | 1 | Auto DB schema creation on first launch |
| FR87 | 8 | First-launch setup wizard |
| FR88 | 3 | Cover placeholder with media-type icon |
| FR89 | 4 | Borrower detail: active loans list |
| FR90 | 1 | Volume count/status on title detail |
| FR91 | 8 | Initialize default reference data on first launch |
| FR92-FR94 | 1 | Media type assignment, form adaptation, language field |
| FR95 | 5 | Series list with completion status |
| FR96 | 1 | Search by volume label |
| FR97 | 1 | Edit contributor details |
| FR98 | 4 | Edit borrower details |
| FR99 | 5 | Edit series details |
| FR100 | 8 | Reference data deletion protection |
| FR101 | 1 | Genre assignment to title |
| FR102-FR108 | 1 | Dedicated /catalog page, preventive validation, title banner, shortcut, session counter |
| FR109 | 1 | Soft-delete pattern (deleted_at on all tables, active_* queries) — foundation only |
| FR110-FR112 | 8 | Admin Trash page (view, restore, permanent delete) |
| FR113 | 8 | Auto-purge soft-deleted items (30 days) |
| FR114-FR115 | 5 | Similar titles, list/grid browse toggle |
| FR116-FR117 | 2 | Barcode generation for locations, L-code retirement |
| FR118 | 5 | Dewey code field |
| FR119 | 4 | Borrower deletion with guard |
| FR120 | 8 | Admin page 5 tabs structure |
| FR121 | 8 | Setup wizard idempotent steps |
| FR122-FR125 | 11 | Production fixes: ISBN-10 at scan, LoC via SRU, Recent-additions triangle, sticky navigation |
| FR126-FR129 | 11 | `propose` API-key scope, MCP endpoint, agent read tools |
| FR130-FR136 | 11 | Agent proposals: series, metadata, covers, sources, history, resubmission delay |
| FR137-FR140 | 11 | Proposals page: review, accept / reject, edit before accepting, staleness |
| FR141-FR143 | 11 | Expected tomes, wishlist from series detail, access to the proposals page |
| FR144-FR147 | 11 | Accepted fields protected from re-fetch, expected-tome auto-settle at scan, decision trail, manual expected-tome CRUD |
| FR148-FR152 | 12 | ISBN with separators, per-field staleness, providers already searched, readable proposals list, title correction |
| FR161-FR166 | 15 | Instance time zone, MCP skills, series modification proposals, volume value proposals, value coverage |
| FR167-FR171 | 16 | Amounts on the volume page, purchase price proposals, cover upload, scan warning, retry log level |
| FR172-FR177 | 17 | Lowercase V-code, add a volume from the title page, one ISBN rule, typed-code warnings, title id search, default skills |
| FR178-FR182 | 19 | Production watching, backups written and rotated, restore, cover / database consistency |
| FR183-FR185 | 20 | Wish list removal, series gap to the wish list, location description |
| FR153-FR160 | 13 | Date added, move a volume, anomaly marks (by hand and proposed), tome number and hint, owned title fills an expected tome, full location paths |

**NFR Distribution:**
- NFR1-NFR5, NFR7-NFR10, NFR12, NFR14, NFR22-NFR24, NFR26-NFR28, NFR30-NFR32, NFR34-NFR35, NFR38 (foundation) → Epic 1
- NFR6, NFR16-NFR20, NFR33, NFR36, NFR40 → Epic 3
- NFR11 → Epic 4
- NFR13, NFR15 → Epic 7
- NFR37, NFR39, NFR41 → Epic 8
- NFR49 → Epic 19
- NFR8, NFR21, NFR25, NFR29 → Cross-cutting (verified per epic)

**AR Distribution:**
- AR1-AR6, AR8, AR12 (mock basic), AR16-AR18, AR20-AR22, AR24-AR26 → Epic 1
- AR10, AR11 → Epic 2
- AR7, AR12 (mock extended), AR14 → Epic 3
- AR9, AR13 → Epic 7/8
- AR15, AR19 → Epic 7
- AR27, AR28, AR29, AR30, AR31 → Epic 11

**UX-DR Distribution:**
- UX-DR1, UX-DR2 (basic), UX-DR3, UX-DR5 (basic), UX-DR6 (basic), UX-DR10 (basic), UX-DR15, UX-DR23, UX-DR24, UX-DR25 (scan-field, feedback, focus, theme), UX-DR29 (foundation) → Epic 1
- UX-DR11, UX-DR12, UX-DR19 → Epic 2
- UX-DR2 (complete), UX-DR10 (complete), UX-DR22, UX-DR25 (audio.js), UX-DR27 → Epic 3
- UX-DR5 (LoanRow), UX-DR9 → Epic 4
- UX-DR16, UX-DR17, UX-DR18, UX-DR30 → Epic 5
- UX-DR14 (Toast), UX-DR25 (scanner-guard.js) → Epic 7
- UX-DR7, UX-DR20, UX-DR21 → Epic 8
- UX-DR4, UX-DR6 (complete), UX-DR8, UX-DR13, UX-DR26, UX-DR28 → Epic 9
- UX-DR31, UX-DR32, UX-DR33, UX-DR34 → Epic 11
- UX-DR35 → Epic 12
- UX-DR36, UX-DR37 → Epic 13
- UX-DR38, UX-DR39 → Epic 14
- UX-DR40, UX-DR41 → Epic 15
- UX-DR42 → Epic 16
- UX-DR43, UX-DR44 → Epic 17
- UX-DR45, UX-DR46 → Epic 19
- UX-DR47 → Epic 20

**Coverage: 185/185 FRs, 49/49 NFRs, 31/31 ARs, 47/47 UX-DRs — ZERO orphans.** (Epic 11 added 2026-10-27; Epic 12 added 2026-10-30; Epic 13 added 2026-11-03; Epic 14 added 2026-11-04; Epic 15 added 2026-11-04; Epic 16 added 2026-11-06; Epic 17 added 2026-11-09; Epic 18 added 2026-11-11, no new requirement; Epic 19 added 2026-11-18; Epic 20 added 2026-11-26; Epic 21 added 2026-12-05, no new requirement; Epic 22 added 2026-12-23, no new requirement.)

## Epic List

### Epic 1: Je catalogue mon premier livre
The cataloger can scan ISBNs, create titles and volumes, search the catalog, and see scan feedback. The first successful scan validates the entire tool. Project foundation: Docker, DB, Axum server, CI pipeline, design tokens, soft-delete pattern, mock metadata server (2 providers).

**FRs:** FR1-FR10, FR13, FR20-FR23, FR30, FR51-FR54, FR60, FR69 (browser close only), FR78-FR82, FR86, FR88 (basic), FR90, FR92-FR94, FR96-FR97, FR101-FR109 (pattern only)
**ARs:** AR1-AR6, AR8, AR12 (basic), AR16-AR18, AR20-AR22, AR24-AR26
**UX-DRs:** UX-DR1, UX-DR2 (basic), UX-DR3, UX-DR5 (basic), UX-DR6 (basic), UX-DR10 (basic), UX-DR15, UX-DR23, UX-DR24, UX-DR25 (scan-field, feedback, focus, theme), UX-DR29 (foundation)
**NFRs:** NFR1-NFR5, NFR7-NFR10, NFR12, NFR14, NFR22-NFR24, NFR26-NFR28, NFR30-NFR32, NFR34-NFR35, NFR38 (foundation)

#### Story 1.1: Project Skeleton & Foundation (DONE)

As a developer,
I want a fully configured Rust project skeleton with Docker, MariaDB, Axum, Askama, Tailwind, CI pipeline, and initial database schema,
so that all subsequent stories can build on a solid, tested, and deployable foundation.

**FRs:** FR86
**ARs:** AR1-AR6, AR24-AR26
**NFRs:** NFR7, NFR22-NFR24, NFR26-NFR28, NFR30-NFR32, NFR34-NFR35
**UX-DRs:** UX-DR24

#### Story 1.2: Scan Field & Catalog Page

As a librarian,
I want a dedicated /catalog page with a scan input field that detects ISBN/V-code/L-code prefixes,
so that I can begin the scanning workflow with immediate visual feedback.

**FRs:** FR1, FR2, FR10, FR102, FR105, FR106, FR107
**ARs:** AR8, AR16
**NFRs:** NFR2, NFR3, NFR5
**UX-DRs:** UX-DR1, UX-DR3, UX-DR6(basic), UX-DR25(scan-field, focus), UX-DR29(foundation)

**Acceptance Criteria:**

**Given** the application is running and I navigate to `/catalog`,
**When** the page loads,
**Then** I see a scan input field with autofocus, a placeholder "ISBN, V-code, L-code...", and a navigation bar with a link to /catalog.

**Given** I am on any page,
**When** I press the global keyboard shortcut (Ctrl+K or Cmd+K),
**Then** I am navigated to the /catalog page with the scan field focused.

**Given** I type "9782070360246" into the scan field,
**When** the client-side prefix detection runs,
**Then** the system identifies it as an ISBN (978 prefix) before sending to the server.

**Given** I type "V0042" into the scan field,
**When** the prefix detection runs,
**Then** the system identifies it as a V-code (V prefix + 4 digits).

**Given** I type "L0001" into the scan field,
**When** the prefix detection runs,
**Then** the system identifies it as an L-code (L prefix + 4 digits).

**Given** an HTMX response is returned after a scan action,
**When** the response settles,
**Then** the scan field regains focus automatically (via hx-on::after-settle).

**Given** the scan field receives input,
**When** I press Enter,
**Then** the form submits via HTMX POST to /catalog/scan.

**Given** I access /catalog without authentication (no session),
**When** the page loads,
**Then** I am redirected to /login or shown an access denied message (Librarian role required per NFR12).

#### Story 1.3: Title CRUD & ISBN Scanning

As a librarian,
I want to scan an ISBN to create a new title or open an existing one, and optionally create titles manually,
so that I can catalog books efficiently with minimal typing.

**FRs:** FR3, FR6, FR8, FR92, FR93, FR94, FR101
**ARs:** AR17, AR18, AR22
**NFRs:** NFR3, NFR12, NFR38
**UX-DRs:** UX-DR2(basic), UX-DR10(basic)

**Acceptance Criteria:**

**Given** I scan an ISBN that does not exist in the database,
**When** the server processes the scan,
**Then** a new title is created with the ISBN and a default media type (book for 978/979), and a success FeedbackEntry appears in the feedback list.

**Given** I scan an ISBN that already exists in the database,
**When** the server processes the scan,
**Then** the existing title is opened (info FeedbackEntry) instead of creating a duplicate.

**Given** I click the "New title" button (or Ctrl+N) on /catalog,
**When** the title creation form appears,
**Then** I can fill in title, media type (required), genre, language, subtitle, publisher, publication date, and optional ISBN/ISSN/UPC fields.

**Given** I select a media type on the title form,
**When** the media type changes,
**Then** the form adapts to show/hide fields relevant to that media type (e.g., page_count for books, track_count for CDs).

**Given** I submit the title creation form with valid data,
**When** the server processes the request,
**Then** the title is created, the form closes, the title becomes the "current title" in the catalog session, and the context banner updates.

**Given** a title is created,
**When** it is displayed anywhere,
**Then** a media-type placeholder SVG icon is shown as the cover image (since no cover is fetched yet).

**Given** the server encounters an error during title creation,
**When** the error is returned,
**Then** a red FeedbackEntry appears with a localized error message (i18n key, not raw error).

#### Story 1.4: Volume Management

As a librarian,
I want to scan V-code labels to create physical volumes and attach them to the current title,
so that I can track individual copies of each title in my collection.

**FRs:** FR4, FR5, FR7, FR30, FR90
**ARs:** AR22
**NFRs:** NFR3
**UX-DRs:** UX-DR15

**Acceptance Criteria:**

**Given** a title is set as "current title" in the catalog session,
**When** I scan a V-code (e.g., V0042) that does not exist,
**Then** a new volume is created with that label attached to the current title, and a success FeedbackEntry appears.

**Given** I scan a V-code that already exists in the database,
**When** the server processes the scan,
**Then** an error FeedbackEntry appears with "V0042 is already assigned to {title_name}" and the volume is not created.

**Given** no title is set as "current title",
**When** I scan a V-code,
**Then** a warning FeedbackEntry appears indicating I must first scan an ISBN to establish a title context.

**Given** I am on a title detail page,
**When** I click "Add volume",
**Then** a form appears where I can enter a V-code manually to create a new volume for that title.

**Given** a title has volumes,
**When** I view the title detail page,
**Then** I see a volume count and status summary (e.g., "3 volumes: 2 shelved, 1 not shelved") with VolumeBadge status indicators.

**Given** V-codes are entered,
**When** they are validated,
**Then** only the format V followed by exactly 4 digits (V0001-V9999) is accepted.

#### Story 1.5: Contributor Management

As a librarian,
I want to manage contributors (authors, illustrators, etc.) and associate them with titles via roles,
so that I can find titles by contributor and maintain accurate bibliographic data.

**FRs:** FR51, FR52, FR53, FR54, FR97
**NFRs:** NFR12
**UX-DRs:** UX-DR23

**Acceptance Criteria:**

**Given** I am on a title detail page,
**When** I click "Add contributor",
**Then** I can search for an existing contributor by name (autocomplete) or create a new one inline.

**Given** I add a contributor to a title,
**When** I select a role (e.g., author, illustrator, translator),
**Then** a title_contributors junction record is created linking the title, contributor, and role.

**Given** a contributor is already associated with a title in a specific role,
**When** I try to add the same contributor with the same role again,
**Then** the system rejects the duplicate with an error message.

**Given** a contributor is associated with a title,
**When** I try to add the same contributor with a different role (e.g., also translator),
**Then** the system accepts it, allowing multiple roles per contributor per title.

**Given** a contributor is referenced by at least one title,
**When** I try to delete that contributor,
**Then** the system prevents deletion with an error message listing the referencing titles.

**Given** I am viewing a contributor,
**When** I click "Edit",
**Then** I can modify the contributor's name and biography.

**Given** the title detail page is displayed,
**When** contributors are listed,
**Then** they appear in the ContributorList format with full variant (all contributors with roles, clickable names linking to contributor detail).

#### Story 1.6: Search & Browsing

As any user,
I want to search titles as-I-type across multiple fields and browse results with filters and pagination,
so that I can quickly find items in my collection.

**FRs:** FR20, FR21, FR22, FR23, FR96
**NFRs:** NFR1, NFR4
**UX-DRs:** UX-DR5(basic), UX-DR29(foundation)

**Acceptance Criteria:**

**Given** I type at least 2 characters in the home page search field,
**When** I pause typing for the debounce delay (configurable, default 300ms),
**Then** an HTMX request fires and results appear below, searching across title, subtitle, description, and contributor name.

**Given** search results are displayed,
**When** I click on a title,
**Then** I navigate to the title detail page.

**Given** search results are displayed,
**When** I click a genre filter or volume state filter,
**Then** the results are filtered accordingly and the active filter is visually indicated.

**Given** more than 25 results match my search,
**When** the results are displayed,
**Then** classic pagination controls appear (Previous/Next/page numbers) and each page shows 25 items.

**Given** I am on a title detail page,
**When** I click on a contributor name, volume, or other linked entity,
**Then** I navigate to that entity's detail page (cross-entity navigation).

**Given** I search for a V-code (e.g., "V0042"),
**When** the search runs,
**Then** the volume matching that label is found and its parent title is displayed in results.

**Given** 10,000 titles exist in the database,
**When** I perform an as-you-type search,
**Then** results appear within 500ms (NFR1).

#### Story 1.7: Scan Feedback & Async Metadata

As a librarian,
I want to see immediate scan feedback and have metadata fetched asynchronously from external APIs,
so that I can continue scanning without waiting for metadata resolution.

**FRs:** FR13, FR60, FR88(basic), FR103, FR104, FR108
**ARs:** AR7, AR8, AR12(basic)
**NFRs:** NFR3, NFR14, NFR38(foundation), NFR40
**UX-DRs:** UX-DR2(basic), UX-DR3, UX-DR10(basic)

**Acceptance Criteria:**

**Given** I scan an ISBN on /catalog,
**When** the scan is processed,
**Then** a skeleton FeedbackEntry appears immediately (< 500ms) showing "Fetching metadata..." while the async task runs.

**Given** the async metadata task completes,
**When** I perform the next HTMX action (e.g., another scan),
**Then** the PendingUpdates middleware delivers the resolved metadata as an OOB swap, replacing the skeleton with a success FeedbackEntry showing the title name and author.

**Given** the async metadata task fails or times out (30s),
**When** the result is delivered,
**Then** a warning FeedbackEntry appears indicating metadata was not found, and the title remains with only the ISBN.

**Given** I scan the same ISBN that was fetched within the last 24 hours,
**When** the metadata is looked up,
**Then** the cached response from metadata_cache is used instead of calling the external API again.

**Given** I scan an invalid ISBN (checksum fails),
**When** client-side validation runs,
**Then** an error FeedbackEntry appears immediately without making a server request (FR103).

**Given** I scan a V-code or L-code that is already assigned,
**When** the scan is processed,
**Then** an error FeedbackEntry appears with specific details about the existing assignment (FR104).

**Given** I have cataloged items during this session,
**When** I look at the catalog page,
**Then** a session counter displays the number of items cataloged (FR108).

**Given** the mock metadata server is running (docker-compose.test.yml),
**When** Playwright e2e tests run,
**Then** metadata responses are deterministic and do not depend on real external APIs (AR12).

#### Story 1.8: Cross-cutting Patterns

As a developer,
I want the application to implement soft-delete, optimistic locking, dark/light mode, session management, and the navigation bar,
so that all entity operations follow consistent patterns and the UI is usable.

**FRs:** FR69(browser close), FR78, FR79, FR80, FR81, FR82, FR86, FR109
**ARs:** AR17, AR20, AR21
**NFRs:** NFR9, NFR10, NFR12, NFR22, NFR31
**UX-DRs:** UX-DR6(basic), UX-DR25(theme), UX-DR29(foundation)

**Acceptance Criteria:**

**Given** a user deletes any entity (title, volume, contributor),
**When** the delete is processed,
**Then** the entity's `deleted_at` is set (soft-delete) and it becomes invisible in all normal views but remains in the database.

**Given** a soft-deleted entity is referenced by active entities,
**When** an admin tries to permanently delete it from Trash,
**Then** the system prevents permanent deletion with an error listing the referencing entities (FR80).

**Given** a title has its last volume deleted,
**When** the delete is processed,
**Then** the title itself is preserved (not cascade deleted) per FR81.

**Given** two users edit the same title simultaneously,
**When** the second user submits their changes,
**Then** the system detects the version mismatch and returns a Conflict error with a "Reload" action (FR82).

**Given** a user's browser theme preference is "dark",
**When** they first visit the application,
**Then** dark mode is applied automatically via `prefers-color-scheme` detection (FR79).

**Given** a user clicks the theme toggle,
**When** the toggle is clicked,
**Then** the theme switches between light and dark mode and the preference is persisted in localStorage (FR78).

**Given** a librarian is authenticated,
**When** they close the browser and reopen it,
**Then** their session is expired (session cookie with no max-age) and they must re-authenticate (FR69).

**Given** a user authenticates,
**When** the session is created,
**Then** the session token is cryptographically random (256-bit), stored as HttpOnly SameSite=Strict cookie (NFR9, NFR10).

**Given** the navigation bar is rendered,
**When** the user views any page,
**Then** it shows links to Home, Catalog (if Librarian/Admin), and a theme toggle, with the current page highlighted.

**Given** all queries in the codebase,
**When** they select from entity tables,
**Then** they follow the `active_*/deleted_*/no-prefix` naming convention and include `deleted_at IS NULL` on every table in JOINs.

### Epic 2: Je sais où sont mes livres
The cataloger can create a storage location hierarchy, generate and print barcode labels, shelve volumes by scanning volume + location, and browse shelf contents.

**FRs:** FR24-FR29, FR31-FR35, FR116-FR117
**ARs:** AR10, AR11
**UX-DRs:** UX-DR11, UX-DR12, UX-DR19

### Epic 3: Tous mes médias sont gérés
The cataloger can scan CDs, DVDs, BD, magazines. Metadata arrives from 8 API sources with intelligent fallback. Cover images download and resize automatically. The feedback list operates at full capacity with audio, fading, and error persistence.

**FRs:** FR9, FR11-FR12, FR14-FR19, FR61-FR64, FR85, FR88 (complete), FR93
**ARs:** AR7, AR12 (extended), AR14
**NFRs:** NFR6, NFR16-NFR20, NFR33, NFR36, NFR40
**UX-DRs:** UX-DR2 (complete), UX-DR10 (complete), UX-DR22, UX-DR25 (audio.js), UX-DR27

### Epic 4: Je gère mes prêts
The cataloger can register borrowers, lend volumes, track overdue loans, and process returns with automatic location restoration. The loans page supports scan-to-find.

**FRs:** FR41-FR50, FR89, FR98, FR119
**NFRs:** NFR11
**UX-DRs:** UX-DR5 (LoanRow variant), UX-DR9

#### Story 4.1: Borrower CRUD & Search
**As a** librarian, **I want** to create, edit, search, and delete borrowers, **so that** I can manage the people who borrow from my library.

**FRs:** FR41, FR42, FR98, FR119, FR50
**NFRs:** NFR11

**Acceptance Criteria:**
- Given /borrowers page, when librarian adds a borrower with name/address/email/phone, then the borrower is created and appears in the list
- Given a borrower exists, when librarian searches by name with autocomplete, then matching borrowers appear after 2+ characters
- Given a borrower detail page, when librarian edits contact details and saves, then changes are persisted with optimistic locking
- Given a borrower with no active loans, when admin clicks delete, then a confirmation modal appears and the borrower is soft-deleted
- Given a borrower with active loans, when admin clicks delete, then deletion is blocked with a message showing active loan count
- Given an anonymous user, when they access /borrowers or /borrower/{id}, then they are redirected to login (NFR11)

#### Story 4.2: Loan Registration & Validation
**As a** librarian, **I want** to lend a volume to a borrower, **so that** I can track who has which books.

**FRs:** FR43, FR44, FR47
**NFRs:** NFR11

**Acceptance Criteria:**
- Given a volume and a borrower, when librarian clicks "Lend" on the volume (from /title/{id} or /loans), then a borrower autocomplete appears, and selecting a borrower creates the loan with loaned_at = NOW()
- Given a volume whose condition state is flagged as not loanable, when librarian attempts to lend it, then the loan is blocked with a warning message
- Given the /loans page with a scan field, when librarian scans a V-code, then the matching loan row is highlighted (or "not on loan" feedback if volume is available)
- Given a volume already on loan, when librarian attempts to lend it again, then the loan is blocked with "already on loan" message

#### Story 4.3: Loan Return & Location Restoration
**As a** librarian, **I want** to process book returns with automatic location restoration, **so that** returned books go back where they belong.

**FRs:** FR45, FR46, FR48, FR49

**Acceptance Criteria:**
- Given the /loans page showing all active loans, when librarian clicks "Return" on a loan row, then returned_at is set to NOW() and the volume's location is restored to its previous_location_id
- Given active loans exist, when the /loans page loads, then each loan shows: borrower name, volume label, title, loan duration in days, and a "Return" button
- Given a configurable overdue threshold (default 30 days), when a loan exceeds the threshold, then it is highlighted in red with "overdue" badge
- Given a volume currently on loan, when librarian attempts to delete it, then deletion is blocked with "volume currently on loan" message
- Given the loans page, when loans are displayed, then they are paginated (25 per page) and sortable by borrower/title/date/duration

#### Story 4.4: Borrower Detail & Loan History
**As a** librarian, **I want** to view a borrower's active loans and loan history, **so that** I can manage individual borrower relationships.

**FRs:** FR89

**Acceptance Criteria:**
- Given a borrower detail page at /borrower/{id}, when it loads, then it displays the borrower's contact details and a list of their active loans
- Given a borrower with active loans, when viewing their detail page, then each active loan shows volume label, title, loaned_at date, and duration
- Given the borrower detail page, when librarian clicks "Return" on a loan, then the loan is returned (same behavior as /loans page return)

### Epic 5: Mes séries et ma collection
The cataloger can organize titles into series, visualize gaps, browse the collection with list/grid modes, discover similar titles, and track Dewey codes for physical shelf order.

**FRs:** FR36-FR40, FR54, FR95, FR99, FR114-FR115, FR118
**UX-DRs:** UX-DR16, UX-DR17, UX-DR18, UX-DR30

#### Story 5.1: E2E Stabilization & Test Pattern Documentation
**As a** developer, **I want** a reliable E2E test suite running green against Docker, **so that** feature work on Epic 5+ can trust automated regression detection.

**Source:** Epic 4 retrospective (2026-04-04) action items — carried items #1 (stabilize 6 failing E2E tests) and #2 (document E2E patterns in CLAUDE.md). Team agreement: no Epic 5 feature story enters in-progress until 5-1 is done.

**Scope (technical debt, not FRs):**
- Fix 6 fragile E2E tests: HTMX timing, data isolation between parallel tests, volume edit navigation for non-loanable test
- Document E2E patterns in CLAUDE.md: data isolation, HTMX wait strategies, login fixtures vs cookie injection, shared-DB test ordering
- Verify `cargo sqlx prepare --check` runs clean and add it as a CI gate

**Acceptance Criteria:**
- Given the full E2E suite running against `docker compose -f docker-compose.test.yml`, when `npm test` runs, then 100% of tests pass reliably across 3 consecutive runs (zero flakes)
- Given a developer reading CLAUDE.md, when they look for E2E guidance, then they find documented patterns for data isolation, HTMX response waiting, login vs cookie fixtures, and shared-DB test ordering
- Given the 6 previously-fragile tests (loan flows, volume edit, parallel isolation), when each is run 10 times consecutively, then none flakes
- Given a CI pipeline, when `cargo sqlx prepare --check` is added as a gate, then it passes on current `.sqlx/` cache
- Blocker rule: stories 5-2 through 5-8 must not enter in-progress until 5-1 is done

#### Story 5.1b: E2E Data Isolation Architecture
**As a** developer, **I want** the E2E test suite to reach 100% passing with `fullyParallel: true` restored, **so that** feature work on Epic 5+ has trustworthy regression coverage and fast feedback loops.

**Source:** Discovered during story 5-1 implementation (2026-04-05). Baseline audit revealed 47 failures (not ~6 as estimated in Epic 4 retro). Root cause identified: 11+ spec files share the ISBN constant `9782070360246` and related seed data, causing cascading "already exists" failures regardless of parallel/serial mode. Story 5-1 recovered 11 tests (73 → 84 passing) via serial mode + `loginAs()` helper; 36 failures remain owned by this story. Full audit in `tests/e2e/FLAKY_AUDIT.md`.

**Replaces story 5-1 as the blocker** for Epic 5 feature stories (5-2 through 5-8) until the suite is 100% green and `fullyParallel: true` is restored.

**Acceptance Criteria:**
- Given the E2E test suite, when run against fresh Docker with `fullyParallel: true` restored in `playwright.config.ts`, then all tests pass 120/120 across 3 consecutive fresh-Docker runs (same criterion as story 5-1 AC1)
- Given any two spec files that scan ISBNs, when they run in any order (parallel or serial), then neither depends on the other having or not having scanned the ISBN first (data independence)
- Solution approach: implement one of (or combine) the following, documented in CLAUDE.md:
  - **Option A — Per-spec unique ISBN generator**: introduce `tests/e2e/helpers/isbn.ts` with a function that produces valid EAN-13 ISBNs from a spec-scoped seed; migrate all 11+ specs to use it; extend `e2e-mock-metadata-1` to respond to arbitrary ISBNs with synthetic metadata
  - **Option B — DB reset between spec files**: globalSetup or per-describe `beforeAll` hook that truncates `titles`, `volumes`, `loans`, `borrowers`, `locations` tables via direct DB connection from the test runner
  - **Option C — Idempotent test assertions**: rewrite tests to accept either "success" or "info" feedback variants (loss of specificity, not recommended)
- Delete `tests/e2e/FLAKY_AUDIT.md` once suite reaches 100% green
- Remove the "Known suite state" paragraph from CLAUDE.md's E2E Test Patterns section once resolved
- Restore `fullyParallel: true` and `workers: undefined` (Playwright default) in `playwright.config.ts`
- Verify smoke tests continue to use `loginAs()` helper (do not regress the Rule #7 compliance delivered by 5-1)
- Known remaining failures breakdown (from story 5-1 final audit — 36 tests):
  - ~30 tests: shared ISBN pollution (catalog-title, catalog-volume, catalog-metadata, cover-image, cross-cutting, loan-*, metadata-editing, shelving, location-*, locations, etc.)
  - ~4 tests: smoke tests with downstream state dependencies (epic2-smoke SmokeTestRoom location, borrower-loans smoke lifecycle, metadata-editing smoke, media-type-scanning smoke)
  - ~2 tests: accessibility tests timing out as secondary effects


**As a** librarian, **I want** to be prevented from deleting a contributor still referenced by titles, **so that** I don't leave orphaned references in my catalog.

**FRs:** FR54

**Acceptance Criteria:**
- Given a contributor referenced by at least one title, when librarian clicks delete, then deletion is blocked with a message showing the count of referencing titles
- Given a contributor with zero title references, when librarian clicks delete, then soft-delete proceeds normally via the existing confirmation modal
- Given the error message, when displayed, then it follows the "What happened → Why → What you can do" pattern (NFR38) with i18n key `error.contributor.has_titles`
- Unit test: `ContributorService::delete()` returns `AppError::Conflict` when referencing titles exist
- E2E smoke: create contributor → assign to title → attempt delete → see block message → unassign → delete succeeds

#### Story 5.3: Series CRUD & Listing
**As a** librarian, **I want** to create, edit, and browse series, **so that** I can organize my titles into coherent collections.

**FRs:** FR36, FR95, FR99

**Acceptance Criteria:**
- Given `/series` page, when librarian creates a series with name, type (open/closed), and (if closed) total volume count, then the series is created and appears in the series list
- Given series exist, when any user visits `/series`, then the list shows name, type, owned count, total count (for closed), and gap count, paginated 25/page per NFR39
- Given a series detail page `/series/{id}`, when librarian edits name/type/total count with optimistic locking, then changes are persisted (409 on version mismatch)
- Given a closed series, when librarian tries to set total count below owned count, then the edit is blocked with a preventive validation message
- Given an anonymous user, when they visit `/series` or `/series/{id}`, then they see the list (public read per FR95) — no auth required
- Soft delete pattern: `series` table gets `deleted_at`, `version`, `created_at`, `updated_at` columns; unique(name) WHERE deleted_at IS NULL
- Unit tests: SeriesModel CRUD, optimistic locking
- E2E smoke: create closed series → visit detail → edit → verify persistence

#### Story 5.4: Title-to-Series Assignment & Gap Detection
**As a** librarian, **I want** to assign titles to a series with a position number and see which volumes are missing, **so that** I can identify gaps in my collection.

**FRs:** FR37, FR38, FR39
**UX-DRs:** UX-DR16 (SeriesGapGrid)

**Acceptance Criteria:**
- Given a title detail page, when librarian assigns the title to a series with a position number, then the assignment is persisted with unique(series_id, position) constraint
- Given a series with assigned titles, when viewing `/series/{id}`, then SeriesGapGrid displays filled squares for owned positions and empty squares (with diagonal hatch pattern for colorblind accessibility) for missing positions, 8 per row desktop / 4 tablet
- Given a filled square, when clicked, then it navigates to the title detail page
- Given a square is hovered, when the user waits, then a tooltip shows the position number and title name (or "Missing" for empty)
- Given a closed series with total=10 and titles at positions [1,2,4,7], when `/series/{id}` loads, then gap count displays "6 missing" and the grid shows 4 filled + 6 empty squares
- Given an open series, when viewed, then no total/gap count is shown (only owned titles list)
- Unit test: gap detection algorithm for closed series
- E2E smoke: create closed series → assign titles at positions 1,3 → verify gap grid shows position 2 as missing

#### Story 5.5: BD Omnibus Multi-Position Volume
**As a** librarian, **I want** to register a BD omnibus as a volume covering multiple positions in a series, **so that** my gap detection accurately reflects reality when I own an omnibus instead of individual issues.

**FRs:** FR40

**Acceptance Criteria:**
- Given a title assigned to a series, when librarian creates a volume and marks it as "omnibus", then they can specify a position range (e.g., positions 1-3) instead of a single position
- Given an omnibus volume covering positions [5,6,7] in a series, when `/series/{id}` renders the gap grid, then positions 5, 6, 7 all display as filled
- Given a filled square backed by an omnibus, when clicked, then it navigates to the omnibus volume's title detail
- Given a series where the same position is covered by both an individual title and an omnibus, when rendered, then both contribute to "filled" (idempotent, no error)
- Migration: add `volume_series_positions` link table supporting N positions per volume
- Unit test: gap calculation with mixed individual + omnibus assignments
- E2E: create series → add omnibus covering 3 positions → verify grid filled

#### Story 5.6: Browse List/Grid Toggle with Persistent Preference
**As a** user, **I want** to toggle between list and grid display modes when browsing titles, **so that** I can see more titles at once (grid) or more detail per title (list) depending on my task.

**FRs:** FR115
**UX-DRs:** UX-DR17 (TitleCard), UX-DR18 (BrowseToggle)

**Acceptance Criteria:**
- Given `/catalog` or any browse view, when the page loads, then a BrowseToggle radiogroup (list/grid) is visible at the top
- Given list mode, when rendered, then each TitleCard shows cover on left + title/contributors/year/media icon on right (single row)
- Given grid mode, when rendered, then each TitleCard shows cover on top + title below, with hover overlay revealing contributors + media icon + volume count + any status badge
- Given a touch device in grid mode, when user taps a card, then first tap shows overlay, second tap navigates to title detail
- Given a user changes the toggle, when navigating away and back, then the preference persists (cookie or localStorage, per-user session)
- ARIA: BrowseToggle uses `role="radiogroup"` with keyboard arrow navigation per WCAG 2.2 AA
- Unit test: TitleCard template rendering both modes with/without optional fields
- E2E: load catalog → toggle grid → verify layout → reload → verify grid persisted

#### Story 5.7: Similar Titles Section
**As a** user, **I want** to see similar titles on a title detail page, **so that** I can discover related books in my own collection.

**FRs:** FR114
**UX-DRs:** UX-DR30

**Acceptance Criteria:**
- Given a title detail page, when it loads, then a "Similar titles" section displays up to 8 related titles using the priority order: same series > same author/contributor > same genre+publication decade
- Given fewer than 8 candidates across all criteria, when rendered, then the section shows only the matches (no padding)
- Given zero candidates, when rendered, then the "Similar titles" section is entirely absent (not shown as empty)
- Given a title without a publication year, when candidates are computed, then that title is excluded from genre+decade matching (series and contributor matching still apply)
- Given a similar title card, when clicked, then navigation goes to that title's detail page
- Performance: similar titles query must complete in < 200ms for a catalog of 10k titles (single query with UNION, not N+1)
- Unit test: priority algorithm with mixed candidate sources
- E2E: create 3 titles by same author → view one → verify other 2 appear in Similar Titles

#### Story 5.8: Dewey Code Management
**As a** librarian, **I want** to assign a Dewey code to a title, **so that** I can sort my physical shelves by classification.

**FRs:** FR118

**Acceptance Criteria:**
- Given the title detail/edit form, when librarian enters a Dewey code (optional free-text field), then it is persisted on the title
- Given a title created via ISBN scan with BnF metadata that includes a Dewey code, when the title is created, then the Dewey field is pre-filled
- Given a catalog sort by Dewey code, when applied, then titles are sorted alphanumerically by dewey_code with NULL values last
- Given search/filter UI, when user searches, then Dewey code is NOT a searchable or filterable field (physical sort order only, per FR118)
- Migration: add `dewey_code VARCHAR(32) NULL` to titles table
- Unit test: sort order with NULL last
- E2E: edit title → set Dewey "843.914" → verify persisted → sort catalog by Dewey → verify ordering

### Epic 6: Pipeline CI/CD et fiabilité
Inserted 2026-04-13 (between Epic 5 closure and original Epic 6/auth work). Groups the infrastructure and debt-cleanup needed before v1 release can be contemplated: a GitHub Actions CI/CD pipeline with automated Docker Hub publishing, plus the three carry-over action items from the Epic 5 retrospective (seeded librarian user + `loginAs(role)`; `manually_edited_fields` race fix; `waitForTimeout` E2E cleanup with a grep gate). Closing this epic produces a pushable GitHub repo with gated merges to `main`, plus the prerequisites that unblock Epic 7 (multi-role auth) E2E stories.

**Source:** Sprint planning decision 2026-04-13 after Epic 5 retrospective. No FR/NFR mapping — this is tooling + test-debt work.

**Stories:**

#### Story 6.1: GitHub repo + CI/CD pipeline + Docker Hub publishing
**As a** project maintainer, **I want** every push validated by an automated pipeline and every tagged release producing a Docker Hub image, **so that** I can ship mybibli with confidence and without manual image-building.

**Acceptance Criteria:**
- Given the `github.com/guycorbaz/mybibli` repo exists, when the current `master` branch is renamed to `main` and pushed via SSH, then the remote tracks `origin/main` and all existing history is preserved
- Given a GitHub Actions workflow file, when any push or PR runs, then 3 jobs execute in parallel: `rust-tests` (clippy + cargo test lib/bins + sqlx prepare --check), `db-integration` (MariaDB 10.11 service container + the 3 integration-test crates), `e2e` (Docker Compose stack + Playwright full suite)
- Given a PR, when any of the 3 gate jobs fails, then the PR cannot merge
- Given a push to `main` that passes all 3 gates, when the `docker-publish` job runs, then a `mybibli:main-<sha7>` image is pushed to Docker Hub
- Given a git tag matching `v<semver>` (e.g. `v0.1.0`), when the tag is pushed, then the pipeline verifies `Cargo.toml` version matches the tag and fails otherwise; on match, it builds and pushes `mybibli:<semver>` + `mybibli:latest`
- Given an E2E or integration-test failure, when the job completes, then Playwright traces and screenshots are stored as GitHub artifacts
- Given the Docker Hub secret `DOCKERHUB_TOKEN`, when configured in GitHub repo secrets, then the publish step authenticates and succeeds (not committed to repo)

#### Story 6.2: Seeded librarian user + `loginAs(page, role?)`
**As a** test author, **I want** a seeded librarian-role user and a role-aware `loginAs()` helper, **so that** I can write multi-role E2E tests before Epic 7 starts.

**FRs touched:** none (test infrastructure)

**Acceptance Criteria:**
- Given the dev migration set, when a fresh DB is bootstrapped, then both an `admin` user (existing) and a `librarian` user are seeded with known passwords
- Given `loginAs(page, "admin")` or `loginAs(page, "librarian")` is called in a test, when the helper runs, then the real browser login flow completes and the session cookie reflects the requested role
- Given `loginAs(page)` without a role argument, when called, then behavior is unchanged (logs in as admin) for backward compatibility across existing 133 tests
- Given one existing smoke test is migrated to librarian role, when it runs, then it passes and demonstrates the end-to-end pattern
- Full E2E suite remains green (133+/133+) on parallel mode

#### Story 6.3: Fix `manually_edited_fields` + background-fetch race
**As a** librarian, **I want** my manually-edited metadata to survive a concurrent background metadata fetch, **so that** typing over an auto-populated field is not silently overwritten.

**FRs touched:** NFR11 (reliability), NFR28 (data integrity)

**Acceptance Criteria:**
- Given `tasks/metadata_fetch.rs::update_title_from_metadata`, when it runs, then it respects both the current `manually_edited_fields` JSON and the optimistic `version` column — a concurrent manual edit cannot be silently overwritten
- Given `src/routes/titles.rs::confirm_metadata`, when the `accept_<field>` checkbox is checked but the form value equals the kept value, then the `manually_edited_fields` flag is NOT cleared for that field
- Given `src/routes/titles.rs::confirm_metadata`, when the accepted form value differs from the previously-edited value, then the flag IS cleared (existing behavior for the true "accept replacement" case)
- Unit tests: both branches per field for at least 3 representative fields (publisher, dewey_code, subtitle)
- Integration test via `#[sqlx::test]`: race scenario where a manual edit + background fetch both target the same title; the manual edit wins

#### Story 6.4: Cleanup `waitForTimeout` + grep gate
**As a** test author, **I want** every E2E wait expressed as a DOM-state assertion and a CI gate that prevents `waitForTimeout` regressions, **so that** test flakes are bounded and new contributors cannot reintroduce the anti-pattern.

**FRs touched:** none (test infrastructure)

**Acceptance Criteria:**
- Given the current 32 `waitForTimeout` occurrences across 9 specs, when the story completes, then zero remain (`grep -rE "waitForTimeout\\(" tests/e2e/specs/ | wc -l` returns 0)
- Given each replaced wait, when executed, then the test uses an explicit `expect(locator).toBeVisible()`, `.toContainText(/.../i)`, or equivalent DOM-state assertion
- Given CLAUDE.md Build & Test Commands, when read, then it documents the grep gate command as a pre-commit / pre-PR check
- Given the GitHub Actions pipeline from story 6.1, when a PR introduces a new `waitForTimeout`, then the `rust-tests` or `e2e` job fails (pick the cheapest host for the grep)
- Full E2E suite runs green on 5 consecutive fresh-Docker cycles with zero flakes

### Epic 7: Accès multi-rôle & Sécurité
Anonymous users can browse and search without login. Librarian and Admin roles enforce access control. Sessions include inactivity timeout with Toast warning. Language toggle switches between FR/EN.

**FRs:** FR65-FR67, FR69 (timeout + Toast), FR77
**NFRs:** NFR13, NFR15
**ARs:** AR13, AR15, AR19
**UX-DRs:** UX-DR14, UX-DR25 (scanner-guard.js)

**Scope note — anonymous visibility (2026-04-15):** Anonymous users (FR65) can read the public catalog — titles, volumes, series, contributors, locations — but NOT loan-related data (loans, loan history, borrowers). Borrower records and loan data stay behind librarian/admin auth for privacy reasons.

**Stories:**

#### Story 7.1: Anonymous browsing + role gating
**As a** visitor, **I want** to browse and search the catalog without logging in, **so that** I can explore Guy's library before deciding to request access; **and as a** librarian/admin, **I want** cataloging, editing, loan, and admin operations strictly gated by role, **so that** unauthorized users cannot mutate state or access private data.

**FRs:** FR65, FR66, FR67
**NFRs:** NFR13

**Acceptance Criteria:**
- Given an anonymous visitor (no session cookie), when they navigate to `/catalog`, `/series`, a title detail page, a volume detail page, a contributor page, or a location browse page, then the page renders with read-only affordances (no edit/delete/create buttons, no loan actions, no scan field)
- Given an anonymous visitor, when they attempt to access `/loans`, `/borrowers`, or any borrower/loan detail route, then the middleware redirects them to `/login` with a return URL
- Given an anonymous visitor, when they attempt a write route (POST/PUT/DELETE to titles, volumes, contributors, locations, series, loans, borrowers), then the server returns 303 redirect to `/login` (HX-Redirect for HTMX) and no state change occurs
- Given a librarian-role user, when they attempt admin-only routes (user management, system configuration, settings), then the server returns 403 Forbidden rendered via AppError → FeedbackEntry
- Given an admin-role user, when they access any route, then all operations are permitted
- Given the nav bar, when rendered for an anonymous user, then the "Login" link is visible and cataloging/loan/admin nav items are hidden; for librarian, admin items are hidden; for admin, all items are visible
- Route audit: every existing route in `src/routes/` is annotated with its required role (Anonymous / Librarian / Admin) in a single reference table committed to the repo
- Unit tests: role-gating middleware rejects/allows for each of the 3 roles × at least 2 representative routes per role
- E2E smoke (Foundation Rule #7): blank browser → browse catalog anonymously → click a title → verify read-only → attempt `/loans` → verify redirect → login as librarian → verify cataloging unlocked → verify admin route still 403

#### Story 7.2: Session inactivity timeout + Toast warning
**As a** logged-in user, **I want** my session to expire after a period of inactivity with a 5-minute Toast warning, **so that** an unattended browser does not leave the app open indefinitely, and I never lose work silently.

**FRs:** FR69 (inactivity timeout + Toast — browser-close side already delivered in Epic 1)
**ARs:** AR13
**UX-DRs:** UX-DR14

**Acceptance Criteria:**
- Given the `sessions` table, when the migration runs, then a `last_activity TIMESTAMP NOT NULL` column is added (default `CURRENT_TIMESTAMP`), backfilled for existing rows, and indexed for the cleanup query
- Given any authenticated request, when it passes through the session middleware, then `last_activity` is updated to `NOW()` before the handler runs
- Given an authenticated request, when `NOW() - last_activity > inactivity_timeout` (from `AppSettings`, default 4 hours), then the session is invalidated (soft-delete or row removal) and the middleware returns 303 redirect to `/login` (HX-Redirect for HTMX)
- Given `AppSettings`, when `inactivity_timeout_seconds` is configurable via the settings table (read into `Arc<RwLock<AppSettings>>`), then changing it takes effect for new session checks without restart
- Given a logged-in user on any page, when the remaining time before expiry drops to 5 minutes, then a Toast slides down with i18n-aware text (EN/FR), a "Stay connected" button that issues a keep-alive POST to refresh `last_activity`, and a dismiss affordance
- Given the "Stay connected" button is clicked, when the keep-alive returns success, then the Toast hides and the countdown resets
- Given the Toast is dismissed without action, when the 5 minutes elapse, then the next request returns a redirect to `/login` and the page shows a "Session expired" feedback entry after re-login (optional)
- JS: new `toast.js` module (or extend existing JS) — no new framework dependency, follows the UX-DR25 7-module pattern
- i18n: EN + FR keys for Toast text, "Stay connected", "Session expired"
- Unit tests: middleware invalidation boundary (just before vs just after timeout); keep-alive handler; Toast time calculation
- E2E: shorten `inactivity_timeout` to e.g. 90 s via settings seed for the test, log in, wait, verify Toast appears, click "Stay connected", verify session extended; second test: wait through timeout, verify redirect

#### Story 7.3: Language toggle FR/EN
**As a** user (anonymous or authenticated), **I want** to switch the UI language between French and English from a visible toggle, **so that** I can use the app in my preferred language and the choice persists across sessions.

**FRs:** FR77
**ARs:** AR19

**Acceptance Criteria:**
- Given the nav bar, when rendered, then a language toggle (FR / EN) is visible for all roles including anonymous
- Given the toggle is clicked, when the browser navigates, then it performs a full page reload (not HTMX swap) to the same route with the new language applied (AR19)
- Given no explicit preference, when the app renders, then the default language is French (Guy's primary language) unless `Accept-Language` strongly prefers English
- Given a language choice is made, when the response is returned, then the preference is stored in a cookie `lang=fr|en` (SameSite=Lax, 1-year max-age) and honored on subsequent requests
- Given an authenticated user with a `users.preferred_language` column, when logged in, then the cookie is synced to the DB preference on login and writes to both on toggle
- Given `rust_i18n::t!()` wiring, when a request arrives, then the locale is set from (1) query param override `?lang=`, (2) cookie, (3) user preference, (4) `Accept-Language`, (5) default `fr`
- Given the toggle on any page, when clicked, then the user returns to the same URL (not the home page) with the new language
- i18n key audit: every user-visible string in templates and JS has both EN and FR translations (grep gate in CI: zero `t!("key")` calls without matching EN+FR entries)
- Unit tests: locale resolution priority chain; cookie round-trip
- E2E: anonymous visitor toggles FR→EN on `/catalog`, verify page reloads with EN strings, verify cookie set, navigate, verify EN persists; login, verify DB preference updated

#### Story 7.4: Content Security Policy headers
**As the** project maintainer, **I want** strict CSP headers on every response, **so that** XSS vectors (inline scripts, malicious external resources) are blocked while legitimate cover-image sources still load.

**NFRs:** NFR15

**Acceptance Criteria:**
- Given an Axum middleware layer, when any response is produced, then the `Content-Security-Policy` header is set with directives: `default-src 'self'`; `script-src 'self'` (no `'unsafe-inline'`, no `'unsafe-eval'`); `style-src 'self'` (Tailwind is precompiled — no inline styles); `img-src 'self' data: https://<bnf-cover-host> https://books.google.com https://*.googleusercontent.com` (exact hostnames defined in the architecture doc); `connect-src 'self'` (HTMX same-origin); `font-src 'self'`; `frame-ancestors 'none'`; `base-uri 'self'`; `form-action 'self'`
- Given any HTMX interaction, when it runs, then no CSP violation is logged in the browser console (test manually via E2E + DevTools assertion)
- Given a cover-image URL from BnF or Google Books, when rendered on a title detail page, then it loads successfully under the CSP
- Given the CSP, when a developer accidentally introduces an inline `<script>` or `style`, then the browser blocks it AND the E2E test fails
- Additional security headers set by the same middleware: `X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`, `Referrer-Policy: strict-origin-when-cross-origin`, `Permissions-Policy: camera=(self)` (scanner needs camera on same origin)
- CSP report-only mode available via env var `CSP_REPORT_ONLY=true` for debugging, default off in production
- Unit test: middleware sets expected headers on a sample response
- E2E: load `/catalog`, title detail with external cover, login flow — verify no CSP violations reported; inject a test inline script via DOM mutation and verify it is blocked

#### Story 7.5: Scanner-guard modal interception
**As a** librarian scanning barcodes, **I want** the scanner input to be captured by any open modal, **so that** a scan performed while a confirmation dialog is open does not leak into the background scan field and trigger an unintended catalog action.

**UX-DRs:** UX-DR25 (scanner-guard.js — last of the 7 JS modules)

**Acceptance Criteria:**
- Given `tests/e2e/helpers/scanner.ts` stub (noted as tech debt in CLAUDE.md), when this story runs, then the stub is either completed to a functional helper or the story explicitly reuses the existing `scan-field.js` test hooks
- Given a new `scanner-guard.js` module, when any modal (Askama `<dialog>` or the existing confirmation components) opens, then the module installs a keydown capture listener at `document` level that routes scanner-pattern events (fast sequence ending in Enter, per `scan-field.js` heuristic) to the modal's focused input instead of the background `#scan-field`
- Given a modal closes, when the event fires, then the guard listener is removed and the background scan field resumes receiving events
- Given a scan occurs with no modal open, when detected, then behavior is unchanged (scan field receives it)
- Given nested modals (unlikely but possible), when opened, then the guard stacks correctly (LIFO) and the topmost modal captures scans
- Integration with `mybibli.js`: `scanner-guard.js` is imported and initialized in the entry point alongside the other 6 modules (scan-field, feedback, audio, theme, focus, scanner-guard, mybibli)
- Unit tests (JS): simulate keydown sequences with/without modal open, verify routing
- E2E: open a confirmation modal (e.g., delete volume confirmation), simulate a barcode scan via keyboard events, verify the scan is consumed by the modal or dropped — never leaks to background `#scan-field`; close modal, perform scan, verify normal flow resumes

### Epic 8: Administration & Configuration
The admin can manage users, configure reference data (genres, states, roles, location node types), manage system settings and metadata provider API keys, view system health, and manage the Trash (soft-deleted items including restore and permanent delete). The setup wizard guides first-time configuration.

**FRs:** FR68, FR70-FR76, FR87, FR91, FR100, FR110-FR113, FR120-FR121
**NFRs:** NFR37, NFR39, NFR41
**ARs:** AR9
**UX-DRs:** UX-DR7, UX-DR20, UX-DR21

**Scope note — cross-cutting constraints (2026-04-17, revised 2026-04-18):** NFR37 (no telemetry, all data local) and NFR39 (25 items per page, not user-configurable) are global constraints of the project, not Epic 8 inventions — they surface here because the new admin list views (users, reference data, trash) must comply. NFR41 (reference data not translated in v1) is specific to Epic 8 story 8-4. The original Epic 8 wording "storage hierarchy" was ambiguous: location **node types** (FR73) are configured here (admin sub-table), while the location **tree** itself was delivered by Epic 2. FR91 seeds initial reference data on first boot; the setup wizard (8-8) uses this seed plus admin-specified provider keys. **Story 8-2 (CSRF middleware + form-token injection) was inserted 2026-04-18 to close Epic 7 retro Action 1 — all admin-mutation surfaces (user admin, ref data, settings, trash, setup wizard) depend on it and are renumbered 8-3..8-8.**

**Stories:**

#### Story 8.1: Admin page shell + Health tab
**As an** admin, **I want** a single `/admin` entry point organized as tabs with a Health dashboard as the landing tab, **so that** I can reach all admin operations without nested menus and see at a glance whether the system is healthy.

**FRs:** FR76, FR120
**UX-DRs:** UX-DR7

**Acceptance Criteria:**
- Given an admin-role user, when they navigate to `/admin`, then the page renders with a horizontal tab bar showing 5 tabs: Health (default), Users, Reference Data, Trash, System
- Given a librarian-role user, when they access `/admin` or any `/admin/*` route, then the server returns 403 Forbidden rendered via AppError → FeedbackEntry; anonymous users get the existing 303 redirect to `/login`
- Given the tab bar, when a tab is clicked, then HTMX swaps only the tab panel content (not full page reload), the URL updates with a `?tab=users` query parameter (via `hx-push-url`), and browser Back/Forward navigation restores the correct tab
- Given a deep-link to `/admin?tab=trash`, when the page loads fresh, then the Trash tab is pre-selected and its panel is server-rendered (not fetched via HTMX after load) so JS-disabled users still see content
- Given the Health tab is active, when it renders, then it displays: application version (from build metadata), MariaDB version (from `SELECT VERSION()`), disk usage on the data volume (free/total bytes), entity counts (titles, volumes, contributors, borrowers, active loans — all excluding `deleted_at IS NOT NULL`), and per-provider status (BnF, Google Books — HTTP reachability check with color indicator + last-check timestamp)
- Given the Trash tab label, when rendered, then it shows a badge with the count of soft-deleted items (hidden if 0, red pill with count if > 0) — badge refreshes when tab content is re-fetched
- Given the AdminTabs component, when factored, then it lives at `components/admin_tabs.html` with a `{% block panel %}` slot and is reused by every admin tab (no duplication across 5 handlers)
- Accessibility: tab bar uses `role="tablist"`, each tab has `role="tab"` + `aria-selected`, each panel has `role="tabpanel"` + `aria-labelledby`
- CSP compliance (story 7-4): zero inline styles/scripts in the tab panels or Health rendering — all interactivity via `data-*` attributes routed through existing JS modules
- i18n: EN + FR keys for all 5 tab labels (Santé / Utilisateurs / Données de référence / Corbeille / Système) and all Health labels
- Unit tests: admin-middleware 403 for librarian, 303 for anonymous; tab parameter resolution defaults to `health` when missing or invalid; Health counts exclude soft-deleted
- E2E smoke (Foundation Rule #7): blank browser → login admin → navigate `/admin` → verify 5 tabs visible, Health selected by default, version + MariaDB + counts populated → click each tab → verify URL `?tab=` updates + panel content swaps → attempt `/admin` as librarian → verify 403 feedback entry

#### Story 8.2: CSRF middleware and form-token injection
**As the** project maintainer, **I want** every state-changing request to require a session-bound CSRF token (synchronizer pattern), **so that** cross-site requests from hostile pages cannot trigger logout, language toggle, or any future admin mutation against an authenticated browser — closing the fifth-deferred security commitment before Epic 8's admin-mutation stories land.

**NFRs:** NFR13, NFR15 (defense-in-depth alongside CSP)
**Epic 7 retro Action 1:** This story is the concrete closure option picked over the alternative ("write `docs/auth-threat-model.md` formally accepting the risk"). Four prior deferrals (stories 1-2, 6-x, 7-1, 7-3, 7-4 reviews); the Epic 7 retro flagged a fifth deferral as unacceptable now that admin-mutation surfaces begin in Epic 8.

**Acceptance Criteria:**
- Given a migrated DB, when the migration runs, then `sessions` gets a `csrf_token VARCHAR(64) NOT NULL` column; the login handler generates a 32-byte random base64url token alongside the session token and persists both atomically; a backfill updates any existing session rows with a fresh token so no deployed session breaks
- Given an anonymous visitor (no session row yet), when they first GET any page, then a lazy anonymous session is created with its own `csrf_token` so `/login` and `/language` posts from anonymous users carry a token just like authenticated posts (no "pre-session" special case)
- Given any Askama page template, when rendered, then `BaseContext` (or equivalent common template context) receives a `csrf_token: String` field; `layouts/base.html` emits `<meta name="csrf-token" content="{{ csrf_token|escape }}">` so both form-hidden-input and HTMX-header paths can read it
- Given any `<form method="POST">` template, when rendered, then it includes a hidden `<input type="hidden" name="_csrf_token" value="{{ csrf_token|escape }}">` — this is enforced by `src/templates_audit.rs` which scans `templates/` for `method="post"` / `method="POST"` forms lacking the hidden input and fails `cargo test`
- Given any HTMX request (`hx-post` / `hx-put` / `hx-patch` / `hx-delete`), when submitted, then `static/js/csrf.js` (new module, loaded from `layouts/base.html`) listens for `htmx:configRequest` and sets the `X-CSRF-Token` header from the `<meta name="csrf-token">` element — no inline script, CSP-compliant
- Given a POST / PUT / PATCH / DELETE request, when the CSRF middleware runs, then it validates the token with constant-time comparison against `sessions.csrf_token` from one of: (a) `X-CSRF-Token` header, (b) `_csrf_token` form field — if both are present the header wins; if neither is present or values mismatch the middleware returns 403 Forbidden rendered via `AppError::Forbidden` → existing FeedbackEntry pipeline
- Given the CSRF middleware, when it decides to validate, then GET / HEAD / OPTIONS requests are never validated; only state-changing methods are; all `/static/*` and `/covers/*` requests pass through untouched
- Given a carved-out endpoint, when the routing table declares it, then the CSRF check is skipped via explicit route-level opt-out (central allowlist in `src/middleware/csrf.rs::CSRF_EXEMPT_ROUTES`) — initial allowlist: `POST /login` only (unauthenticated token cannot be obtained before the session exists; SameSite=Lax on the session cookie is the login-CSRF mitigation, documented in the middleware doc). No other route is exempt; adding one requires editing the allowlist (review signal).
- Given `GET /logout`, when the template renders the nav bar, then the `<a href="/logout">` becomes `<form method="POST" action="/logout">` with the hidden token input; the route table drops the GET-method variant so a bare `<img src="/logout">` attack is no longer viable (closes Epic 7 deferred finding)
- Given the middleware wiring in `src/routes/mod.rs::build_router`, when CSRF is added, then the layer order becomes `Logging → Auth (Session extractor) → CSRF → [Handler] → PendingUpdates → CSP` so the CSRF layer runs AFTER Session extraction (it needs `sessions.csrf_token`) but BEFORE handlers (so handlers never see invalid requests); wired via `axum::middleware::from_fn_with_state`
- Given a token lifecycle, when a user logs in / logs out, then the CSRF token rotates (new token on login, old session row soft-deleted on logout so its token is dead); within a logged-in session the token stays stable (no per-request rotation — minimizes HTMX complexity)
- Given a 403 CSRF rejection on HTMX, when returned, then the response includes `HX-Trigger: csrf-rejected` so client-side JS (new listener in `static/js/mybibli.js`) shows a FeedbackEntry "Please refresh the page and retry" — recovers from stale tokens after long idle without a page reload panic
- Unit tests: token generation is 32 bytes base64url (same entropy as session token); middleware accepts matching header, accepts matching form field, rejects missing, rejects mismatch (constant-time); exempt-route list (`/login`) bypasses validation; non-state-changing methods (GET/HEAD/OPTIONS) bypass; `src/templates_audit.rs` integration test adds a form without the hidden input to a test fixture and fails
- Integration tests (`#[sqlx::test]`): login persists `csrf_token`; logout POST invalidates it; language-toggle POST requires it; a second /login from the same browser rotates the token and the old token no longer validates
- E2E smoke: login → navigate to a page with a form → submit with valid token succeeds → tamper the token in DevTools / via `page.evaluate` to a wrong value → resubmit → verify 403 + the "refresh and retry" feedback; GET /logout returns 405 Method Not Allowed (or 404); hitting `/admin` routes with a valid admin session but a stripped token returns 403 (not 500)
- Documentation: `CLAUDE.md` "Key Patterns" section gains a "CSRF token (story 8-2)" bullet describing the token source-of-truth (`sessions.csrf_token`), the template contract (`BaseContext.csrf_token` + base.html meta + form input), the HTMX header contract (`X-CSRF-Token` via csrf.js), and the exempt-route allowlist (`/login` only); architecture Authentication & Security section gets the synchronizer-token diagram

**Out of scope (explicit):**
- Token rotation per-request (stays stable within a session — we would burn HTMX UX for minimal threat-model benefit on a single-user NAS)
- Double-submit cookie pattern (the synchronizer-token pattern is simpler given we already persist sessions server-side)
- CSRF protection for `GET` side-effects that are known to exist (there are none; `GET /logout` is being removed by this story; any future GET-with-side-effect is a separate bug)

#### Story 8.3: User administration
**As an** admin, **I want** to create, edit, deactivate, and reactivate user accounts and assign roles (Librarian, Admin), **so that** I control who can access the app and at what privilege level.

**FRs:** FR68

**Acceptance Criteria:**
- Given the Users tab, when it renders, then it shows a paginated list (25 / page per NFR39) of users with columns: username, role, status (active / deactivated), created date, last login — sorted by username ascending, with filters for role and status
- Given the Users tab, when "New user" is clicked, then a modal (UX-DR8 guard, inherits scanner-guard from story 7-5) opens with fields: username (required, unique, validated server-side), password (required, min 8 chars), role (select: Librarian / Admin), optional full name
- Given an existing user row, when "Edit" is clicked, then a modal opens with fields pre-filled; the password field is blank and is only updated if a new value is submitted (empty input leaves the stored hash untouched)
- Given an existing user, when "Deactivate" is clicked and confirmed, then `users.deleted_at` is set (soft-delete — no hard delete), all of that user's active sessions are invalidated immediately, and the row disappears from the default list; a "Show deactivated" filter restores visibility
- Given a deactivated user, when "Reactivate" is clicked, then `deleted_at` is cleared and the user can log in again on the next attempt
- Given an admin tries to deactivate their own account, when the confirm is submitted, then the server returns 409 Conflict ("Cannot deactivate your own account") rendered via AppError → FeedbackEntry
- Given the last remaining active admin tries to deactivate themselves OR demote their role to Librarian, when submitted, then the server returns 409 Conflict ("At least one active admin must remain") — counted via `COUNT(*) WHERE role='admin' AND deleted_at IS NULL`
- Given a password change, when submitted, then it is hashed through the same argon2 chain established by story 1-9 (minimal-login) — no custom hashing in this story
- Given the form, when it validates, then username uniqueness is checked against active AND deactivated users (reactivating a deactivated username is allowed; creating a new user with a deactivated username is blocked to avoid audit confusion)
- i18n: EN + FR for all field labels, validation errors, and confirm-modal copy
- Unit tests: uniqueness constraint across active + deactivated; last-admin guard (deactivate + demote); self-deactivate guard; password-hash round-trip on edit (empty input leaves hash unchanged); session invalidation on deactivate
- E2E: admin logged in → Users tab → create librarian (verify 25/page list) → log out → log in as new librarian → verify librarian access scope → log back as admin → deactivate librarian → attempt librarian login → verify rejected → reactivate → verify login works; attempt self-deactivate → verify 409 feedback

#### Story 8.4: Reference data management
**As an** admin, **I want** to configure the lists of genres, volume states, contributor roles, and location node types used across the catalog, **so that** the taxonomy matches my library's needs and I can evolve it over time.

**FRs:** FR70, FR71, FR72, FR73, FR91, FR100
**NFRs:** NFR41
**UX-DRs:** UX-DR21

**Acceptance Criteria:**
- Given a fresh install (or migration run on an empty DB), when the app starts for the first time, then default reference data is seeded via migration: genres (fiction, essai, BD, manga, jeunesse, documentaire, poésie, théâtre), volume states (neuf, très bon, bon, moyen, mauvais — with `loanable` flag true/true/true/true/false), contributor roles (auteur, illustrateur, traducteur, préfacier, éditeur scientifique), location node types (bibliothèque, étagère, rayon, case) — seed is idempotent (re-running the migration does not duplicate rows)
- Given the Reference Data tab, when it renders, then it shows 4 sub-sections (one per entity type) each using the `InlineForm` component (UX-DR21): list of current entries, add-new input (Enter to save, Escape to cancel), rename (click-to-edit), delete (icon button) — all sub-sections follow the same keyboard + HTMX behavior
- Given the Volume States sub-section, when a row renders, then it additionally shows a "Loanable" checkbox; toggling it persists immediately via HTMX POST; if the admin disables `loanable` on a state that currently covers at least one volume on an active loan, then a confirm modal lists the affected loans before applying — confirming applies the change AND does NOT auto-return active loans (state change is forward-only)
- Given a user attempts to delete a reference entry that is currently assigned to at least one entity (e.g., genre "fiction" assigned to 42 titles), when the delete is submitted, then the server returns 409 Conflict with a message showing the usage count ("Cannot delete: assigned to 42 titles") and a link to the filtered list filtered by that reference value; the entry remains
- Given a rename, when submitted, then the rename is applied in-place on the reference table row (these tables use surrogate integer keys, so dependent rows keep their FK — no cascading update required)
- Given reference data text (genre names, role names, etc.), when rendered in any template or dropdown, then values are shown as-is in the language of entry regardless of UI language — NFR41 explicitly: v1 does not localize reference data
- Given the InlineForm component, when factored, then it lives at `components/inline_form.html` parameterized by: entity label (singular + plural), list endpoint, save endpoint, delete endpoint — reusable outside Epic 8 for future reference tables
- Given the HTMX save/delete endpoints, when called, then they return only the updated row fragment (not the full list), matching existing patterns (`HtmxResponse` + OOB swap for counters)
- CSP compliance: all checkboxes + inline edit UI use `data-action="..."` delegated handlers — no `onclick=`, no `<style>` inline
- Unit tests: seed idempotency (run seed migration twice, expect same row count); delete guard with usage count per entity type (4 cases); loanable toggle with active-loan detection; rename round-trip (FK referential integrity preserved)
- E2E: admin → Reference Data → add a genre "science-fiction" → verify it appears in the title edit dropdown (EN and FR UI both show "science-fiction" unchanged) → assign genre to a title → attempt to delete "science-fiction" → verify 409 + usage count + link → remove from title → delete genre → verify gone; toggle a volume state from loanable to not-loanable with an active loan → verify warning modal → confirm → verify change applied

#### Story 8.5: System settings
**As an** admin, **I want** to configure application-wide settings (overdue loan threshold, metadata provider API keys, default language), **so that** I can tune behavior without redeploying and updates take effect without restart.

**FRs:** FR74, FR75
**ARs:** AR9

**Acceptance Criteria:**
- Given the System tab, when it renders, then it shows a form with: overdue loan threshold (integer, days, default 30), per-provider API key fields (one row per provider enumerated by `metadata/` — currently BnF, Google Books), default app language (FR / EN per story 7-3), and a "Save" button per logical group
- Given a setting is saved, when the handler completes, then the `settings` table row is updated (optimistic locking via `version` per services/locking.rs) AND the `Arc<RwLock<AppSettings>>` cache held by `AppState` is invalidated + reloaded so the new value takes effect on the next request without restart — AR9 is the load-bearing requirement here
- Given API key fields on read, when rendered, then existing values are shown masked (e.g., `••••••••ab12` — last 4 chars only); the unmasked value is never sent to the browser; on submit, an unchanged field (masked value returned verbatim) is detected server-side and skipped (no re-write, no re-hash)
- Given an invalid value (e.g., negative overdue threshold, or `0`), when saved, then the server returns 400 BadRequest with a field-level error rendered via FeedbackEntry, the stored value stays, and the form re-renders with the invalid input preserved for correction
- Given concurrent admin edits on the same setting row, when optimistic locking detects a conflict (`WHERE version = ?` affected-rows = 0), then the second save returns 409 Conflict with a message "Settings were modified by another admin — reload and retry" (reuses services/locking.rs error path)
- Given the overdue threshold is changed from 30 to 14, when the next `/loans` render runs, then loans with age > 14 days are flagged overdue (threshold is computed at query time, not stored denormalized — no migration, no background recalc)
- Given API keys, when stored in `settings`, then they are stored in plaintext (no encryption at rest — this is documented as an accepted trade-off in the architecture because of NFR37: single-host local deployment, no network egress except metadata fetches)
- Given the language default change, when saved, then it affects only new anonymous sessions with no `lang=` cookie (per story 7-3 locale resolution chain) — existing users' preferences are untouched
- Unit tests: save → subsequent `AppSettings` read returns new value without process restart; optimistic-locking conflict path; API key masking on read; masked-value-unchanged detection on write
- E2E: admin → System → change overdue threshold from 30 to 14 → save → navigate to `/loans` → verify a loan aged 20 days is now flagged overdue (was not before) → change back to 30 → verify no longer flagged; enter a fake BnF key → save → reload → verify masked → clear input and re-save → verify cleared; trigger concurrent save via two browser tabs → verify second returns 409 feedback

#### Story 8.6: Trash view and restore
**As an** admin, **I want** to see all soft-deleted items across the app and restore any of them within the 30-day retention window, **so that** accidental deletions are recoverable without restoring from a DB backup.

**FRs:** FR110, FR111

**Acceptance Criteria:**
- Given the Trash tab, when it renders, then it shows a paginated list (25 / page per NFR39) of all soft-deleted items across entity types with columns: item name (title / volume / contributor / borrower / location / series / genre / etc.), entity type, deletion date, days remaining before purge (`30 - DATEDIFF(NOW(), deleted_at)`, floored at 0) — sorted by most-recently-deleted first
- Given the Trash query, when it runs, then it UNIONs SELECTs across all tables enumerated in the `services/soft_delete.rs` whitelist — no table is queried that is not whitelisted (the query is generated from the whitelist to keep them in sync)
- Given the Trash filter bar, when the admin filters by entity type (dropdown) or searches by name (debounced HTMX input), then only matching rows are shown; filters combine (type AND name)
- Given an item row, when "Restore" is clicked, then the server clears `deleted_at`, bumps `version`, and returns a FeedbackEntry "Restored: {name}" — the row is removed from the Trash list via OOB swap; the Trash badge count in the tab bar decrements via OOB swap too
- Given a restore request, when the entity has associations that changed during the item's soft-delete (e.g., a volume's series position was reassigned to a different volume, a title's genre was renamed or deleted, a contributor was merged), when processed, then the server detects the conflict and returns a conflict-resolution modal listing: which associations cannot be re-established verbatim, and an explicit choice — "Restore with conflicts cleared" (nullifies the conflicting FKs and restores the entity) or "Cancel"
- Given a restore is attempted on an item whose parent was hard-purged (e.g., a volume whose parent title was permanent-deleted — scenario only possible after story 8-7 ships), when processed, then the server returns 409 Conflict ("Parent no longer exists — cannot restore") rendered via FeedbackEntry
- Given concurrent admin sessions, when admin A restores an item that admin B has open in their Trash, then admin B's list refresh (on next OOB sweep or manual reload) no longer shows the restored item
- CSP compliance: conflict modal uses the UX-DR8 modal component (inherits scanner-guard from 7-5), no inline handlers
- Unit tests: UNION query covers every whitelisted table and only whitelisted tables; series-position conflict detection; reference-data rename/delete conflict detection; parent-hard-purge detection; `version` bump on restore
- E2E: admin → catalog → soft-delete a title → Trash tab → verify title appears with correct days-remaining + type badge → click Restore → verify title back in catalog, gone from Trash, Trash badge decremented; delete a series with 3 titles → reassign 1 title to another series → attempt restore of original series → verify conflict modal lists the reassigned title → "Restore with conflicts cleared" → verify original series restored with 2 titles (the 3rd stays on the new series)

#### Story 8.7: Permanent delete and auto-purge
**As an** admin, **I want** soft-deleted items to be hard-purged automatically after 30 days and to be able to force permanent deletion sooner from the Trash, **so that** storage stays bounded and items I am certain about are definitively gone.

**FRs:** FR112, FR113

**Acceptance Criteria:**
- Given a Trash row, when "Delete permanently" is clicked, then a confirmation modal opens (UX-DR8 guard + scanner-guard 7-5) with the item name, an explicit warning ("This cannot be undone"), and an input requiring the admin to **type the item name verbatim** to enable the Confirm button (friction pattern matching destructive-action UX)
- Given confirmation, when submitted, then the row is hard-deleted from its table (`DELETE FROM ... WHERE id = ? AND version = ?`), dependent rows are handled according to each table's FK policy (documented in architecture per table — some cascade, some RESTRICT), a row is appended to the `admin_audit` table (who, what entity + id, when — migration creates this table in this story), and the Trash list OOB-swaps the row out
- Given the app boots, when the startup task runs (synchronous, blocking `/admin` + `/catalog` render until it completes — bounded by count), then any row with `deleted_at < NOW() - INTERVAL 30 DAY` across every whitelisted table is hard-purged — results are logged at info level with per-table counts, and the `admin_audit` table records a single "auto-purge" entry per run
- Given a daily scheduled task (`tokio::spawn` + `tokio::time::interval(24h)` started from `main.rs`), when it fires (first run 24h after boot, configurable via `settings.auto_purge_interval_seconds` default 86400), then the same 30-day purge runs — same audit log
- Given a hard-purge runs, when it processes a table, then it respects FK dependencies by deleting in the order defined by the whitelist's declared dependency graph (children first, then parents) and uses a single transaction per entity family so partial failures don't leave orphans; on FK violation it rolls back, logs the error, and continues to the next family
- Given the auto-purge encounters an error (FK violation, DB unavailable, lock timeout), when it fails, then it logs an error but does NOT abort app startup and does NOT crash the daily interval task; the next scheduled run retries
- Given permanent delete is attempted on an item that no longer exists in Trash (e.g., already permanent-deleted by another admin, or auto-purged), when submitted, then the server returns 404 NotFound ("Item already gone") rendered via FeedbackEntry
- Guards: admin cannot permanent-delete themselves, cannot permanent-delete the last active admin user (same rules as story 8-3 but enforced here too); cannot permanent-delete a non-soft-deleted item (hitting this endpoint bypasses the Trash should return 400)
- Unit tests: 30-day boundary (row at 29d stays, row at 31d purged); FK dependency ordering generates correct DELETE sequence; idempotency (running purge twice on empty Trash does not error); last-admin guard on permanent delete; `admin_audit` row shape
- E2E: admin → Trash → a soft-deleted title → "Delete permanently" → verify friction modal requires typing the title name → confirm → verify gone from Trash AND not recoverable (no DB row); boot app with a seeded 31-day-old soft-deleted fixture → verify auto-purge removed it AND `admin_audit` has a row AND logs show the count

#### Story 8.8: First-launch setup wizard
**As a** first-time user installing mybibli, **I want** a setup wizard that guides me through creating the admin account and initial configuration, **so that** I can start using the app without editing migrations or seed files by hand, and resuming after an interruption does not destroy what I already entered.

**FRs:** FR87, FR121
**UX-DRs:** UX-DR20

**Acceptance Criteria:**
- Given a fresh install (no user with role `admin` exists AND `settings.setup_completed_at` IS NULL), when any route is requested, then the setup middleware intercepts and redirects to `/setup` — the wizard takes over the entire session until completion (except `/static/*` assets and `/healthz`)
- Given `/setup`, when it renders, then it shows a 4-dot progress indicator (Admin → Providers → Preferences → Done), Previous / Next buttons, and one panel per step; the current step is determined server-side (not client-side) from the resume-detection logic below
- Step 1 — Admin account: Given step 1, when the admin submits username + password (min 8 chars) + optional full name, then an admin user is created, the session is authenticated as this user, and the wizard advances to step 2
- Step 2 — Providers: Given step 2, when rendered, then it lists each provider enumerated by `metadata/` with an optional API key input and a "Skip" checkbox per provider — submitting writes the keys to `settings` (plaintext per 8-5 trade-off) and advances; no key is mandatory (the app works without any key, using anonymous provider access)
- Step 3 — Preferences: Given step 3, when rendered, then it shows default language (FR / EN radio) and overdue threshold (integer input, default 30) — submitting writes to `settings` and advances
- Step 4 — Done: Given step 4, when rendered, then it shows a read-only recap of the choices made (admin username, providers with keys set — masked, language, threshold) and a "Complete setup" button — clicking writes `settings.setup_completed_at = NOW()` and redirects to `/catalog`
- Idempotent resume (FR121): Given the admin interrupts the wizard after step 2 (closes the browser), when they restart the app and hit any route, then the setup middleware detects: admin user exists AND `setup_completed_at` IS NULL AND at least one provider key set → resumes at step 3, showing the partially-entered state in editable form (not a blank form); step 1 resume re-uses the existing admin row in edit mode rather than creating a duplicate
- Given the wizard has completed once (`setup_completed_at` IS NOT NULL), when any user later navigates to `/setup`, then the server returns 404 NotFound (the wizard is first-launch-only; ongoing config happens via `/admin`)
- Given the E2E / dev environment needs to bypass the wizard to test other features, when `MYBIBLI_SKIP_SETUP=true` env var is set, then the setup middleware is bypassed and routes render normally — documented in CLAUDE.md, used by the Playwright seed chain
- CSP compliance: the wizard's step transitions and progress-dot highlighting use `data-*` attributes + delegated handlers — no inline scripts or styles
- i18n: every label, button, validation error, and recap in EN + FR; the wizard respects `Accept-Language` on first load (before the user picks a language in step 3)
- Unit tests: resume-detection decides the correct landing step for every partial state (no admin, admin-only, admin + providers, admin + providers + prefs); `setup_completed_at` gates the 404 path; `MYBIBLI_SKIP_SETUP` bypass
- E2E smoke (Foundation Rule #7): start the app with a clean DB (no admin, no `setup_completed_at`) → navigate to `/catalog` → verify redirect to `/setup` step 1 → complete steps 1-4 → verify redirect to `/catalog` → verify `/setup` now returns 404 → verify the new admin can log out and log back in; second test: start at step 3 partial state, close browser, restart app → verify resumes at step 3 with admin username + providers shown in edit mode (not blank)

### Epic 9: Polish UX & Accessibilité
The dashboard shows actionable indicators with counts. Every page has encouraging empty states. Contextual help and keyboard shortcuts are complete. Responsive layouts are optimized per page. The home page scanner state machine handles dual detection. Modals guard destructive actions. WCAG 2.2 AA compliance is verified end-to-end.

**FRs:** FR55-FR59, FR83-FR84
**UX-DRs:** UX-DR4, UX-DR6 (complete — roles, hamburger, scanner auto-close), UX-DR8, UX-DR13, UX-DR26, UX-DR28

**Scope note — split philosophy (2026-04-30):** Epic 9 is decomposed into 22 small, independently shippable stories rather than the original 9. The two patterns that drive the count are (a) **incremental indicator delivery** — story 9.4 lands the FilterTag component end-to-end with the first indicator (unshelved volumes); stories 9.5/9.6/9.7 add the remaining four indicators on the same plumbing as small follow-ups; and (b) **one PR per `hx-confirm=` migration** — story 9.10 lands the Modal component foundation with the first migration (delete borrower); stories 9.11–9.14 each migrate one of the four remaining grandfathered sites, emptying `ALLOWED_HX_CONFIRM_SITES` to `&[]` at 9.14 close. Choosing many small stories over fewer large ones trades retro/review overhead for tighter blast-radius and clearer per-story acceptance — appropriate for an Epic that is fundamentally polish + completion of partial patterns rather than new feature surface.

**Stories:**

#### Story 9.1: Dashboard — global stats card
**As any** user (anonymous or authenticated), **I want** to see global collection stats on the home page, **so that** I get an immediate sense of the catalog's size at a glance.

**FRs:** FR55

**Acceptance Criteria:**
- Given the home page (`/`), when it renders for any role, then a "Collection at a glance" card displays three counts: total active titles, total active volumes, total active loans — each excluding `deleted_at IS NOT NULL` rows
- Given the counts, when computed, then they come from a single SQL round-trip (one query with three sub-counts via UNION ALL or three SELECTs in a single transaction) — no N+1, no per-entity lookup
- Given a fresh DB, when the counts are zero, then the card still renders with "0 titles", "0 volumes", "0 loans" — no empty-state hiding (the card is always present; the StatusMessage empty-state for an empty catalog is a separate concern handled by 9.15)
- Given the card, when rendered, then each count line is a clickable link: title count → `/catalog`, volume count → `/catalog?view=volumes` (or equivalent existing route), loan count → `/loans` for librarian/admin, and rendered as plain text with a tooltip "Sign in to view loans" for anonymous users (since `/loans` is gated)
- Given the role-aware link generation, when tested, then anonymous users never receive a link to `/loans` in the rendered HTML (regression guard against accidental over-rendering)
- CSP compliance: card uses Tailwind classes only, no inline styles
- i18n: EN + FR labels ("Collection at a glance" / "Aperçu de la collection", "titles" / "titres", "volumes", "active loans" / "prêts en cours")
- Unit tests: count query returns correct values across scenarios (empty DB, mixed soft-deleted/active); role-aware link generation; soft-delete exclusion
- E2E smoke: anonymous → `/` → verify card with three counts, loan count is plain text; login as librarian → `/` → verify loan count becomes a link → click → `/loans` opens

#### Story 9.2: Dashboard — recent additions
**As any** user, **I want** to see the most recent titles added to the catalog on the home page, **so that** I can quickly browse what is new.

**FRs:** FR56

**Acceptance Criteria:**
- Given the home page, when it renders, then a "Recent additions" section shows the 10 most recently created active titles (sorted by `created_at DESC`, excluding soft-deleted), each displayed via the existing TitleCard component (UX-DR17, list-mode by default)
- Given the section, when fewer than 10 titles exist, then only the existing titles are shown (no padding); if zero titles exist, the section reuses the StatusMessage empty-state (story 9.15) instead of disappearing entirely
- Given a TitleCard, when clicked, then it navigates to `/title/:id` (existing route)
- Given the query, when computed, then it runs as a single SELECT with `LIMIT 10` and joins what is needed for TitleCard rendering (primary contributor, cover URL) — no per-row N+1 metadata fetch; missing covers fall back to UX-DR10 placeholder
- Given the section is visible to anonymous users, when rendered, then no role-gated information leaks (the query SELECTs only public columns)
- CSP compliance: TitleCard is already CSP-clean from Epic 1, no new inline markup
- i18n: EN + FR for section heading ("Recent additions" / "Ajouts récents")
- Unit tests: query returns correct LIMIT and ORDER, soft-deleted titles excluded; query is role-agnostic (no SQL branch on role)
- E2E: anonymous → `/` → verify Recent additions section with up to 10 cards → click first card → verify `/title/:id` opens; create a new title → reload `/` → verify it appears at the top

#### Story 9.3: Dashboard — stats by genre
**As any** user, **I want** to see the catalog distribution by genre, **so that** I can understand the composition of the library.

**FRs:** FR57

**Acceptance Criteria:**
- Given the home page, when it renders, then a "By genre" section displays a list of all genres assigned to at least one active title, with: genre name, title count for that genre, percentage of total active titles with at least one genre (rounded to 1 decimal) — sorted by count descending
- Given the query, when computed, then it joins `titles` with `genres` (or the title↔genre association table) and aggregates with `COUNT(*) GROUP BY genres.id WHERE titles.deleted_at IS NULL AND genres.deleted_at IS NULL` — single round-trip, no N+1
- Given a row, when clicked, then it navigates to `/catalog?genre=<id>` showing only titles of that genre (filter route established by Epic 1 search)
- Given the section, when no genres are assigned anywhere (fresh install), then the section is hidden entirely; the broader empty-catalog UX is handled by StatusMessage in 9.15
- Given a title with no genre, when counts are computed, then it is NOT counted (we count active title-genre assignments, not active titles); the percentage denominator is "active titles with at least one genre" so percentages always sum to 100% across the displayed list
- Given dark mode, when rendered, then the bar/visual uses tokens from UX-DR24 (no hardcoded colors)
- CSP compliance: bar visualization uses predefined Tailwind width classes (e.g., `w-1/4`, `w-1/3`, or arbitrary-value classes via Tailwind v4 — class-based not `style="width: ..."`)
- i18n: EN + FR for section heading ("By genre" / "Par genre"); count + percentage formatting respects locale (FR uses comma decimal separator)
- Unit tests: aggregation query (group + count + percent rounding); soft-delete exclusion; genre with 0 active titles excluded from results
- E2E: seed catalog with mixed genres → `/` → verify By genre section sorted by count desc → click a genre row → verify `/catalog?genre=<id>` filter applies

#### Story 9.4: FilterTag component + first actionable indicator (unshelved volumes)
**As a** librarian, **I want** to see the count of unshelved volumes as a clickable tag on the home page, **so that** I can immediately jump to the list of volumes that need shelving.

**FRs:** FR58 (partial — unshelved indicator)
**UX-DRs:** UX-DR4

**Acceptance Criteria:**
- Given the home page seen by a librarian or admin, when it renders, then a "What needs attention" section displays one or more FilterTag pills; this story delivers the first one — "Unshelved volumes — N" where N is the count of active volumes whose `storage_location_id IS NULL`
- Given the count is zero, when computed, then the tag is hidden entirely (UX-DR4 zero-count rule); the section heading also hides if all tags are zero
- Given the tag is clicked, when activated, then the URL becomes `/?filter=unshelved` and the home page swaps the Recent additions section for a filtered list of the unshelved volumes; the tag morphs into the active filter badge (pill with ✕) per UX-DR4 dual-state
- Given the active filter badge, when its ✕ is clicked, then the URL returns to `/` and the home page restores the default sections (stats card, recent additions, by genre) — HTMX swap only, no full page reload
- Given the FilterTag component, when factored, then it lives at `components/filter_tag.html` parameterized by: label, count, target URL, active-state flag — reusable for the 4 remaining indicators (9.5/9.6/9.7) without modification
- Given URL filter parsing, when handled server-side, then `?filter=<name>` is a closed enum (case-sensitive); unknown values fall back to no-filter (no 400, just ignored) and a warning is logged
- Given the single-active-filter constraint, when one filter is active and another is clicked, then the new filter replaces the old (no AND/OR composition in v1) — matches UX-DR4
- Given an anonymous user crafts `/?filter=unshelved`, when handled, then the filter is ignored (no role-gated leak) and default sections render — anonymous users do not see the "What needs attention" section at all
- CSP compliance: FilterTag is class-driven, no inline styles; clickable behavior is via plain `<a href>` links (HTMX boost-style for partial swap, full-page navigation as JS-disabled fallback)
- i18n: EN + FR for "What needs attention" / "À traiter", "Unshelved volumes" / "Volumes à ranger"
- Unit tests: FilterTag rendering (default + active states); zero-count hiding; unshelved query (active volumes WHERE `storage_location_id IS NULL AND deleted_at IS NULL`); URL filter enum parsing
- E2E smoke (Foundation Rule #7, librarian role): blank browser → login → `/` → verify Unshelved tag with non-zero count → click → verify URL `/?filter=unshelved` and list shows only unshelved → click ✕ → verify default home; create a volume without location → reload → verify count incremented

#### Story 9.5: Indicator — overdue loans
**As a** librarian, **I want** an overdue loans tag on the home page, **so that** I can quickly see and address late returns.

**FRs:** FR58 (partial — overdue indicator)
**UX-DRs:** UX-DR4 (reuses FilterTag from 9.4)

**Acceptance Criteria:**
- Given the home page seen by a librarian or admin, when it renders, then the "What needs attention" section additionally displays an "Overdue loans — N" FilterTag where N is the count of active loans whose age in days exceeds the configured `overdue_threshold` (from `AppSettings`, default 30)
- Given the count is zero, when computed, then the tag is hidden (UX-DR4 zero-count rule)
- Given the tag is clicked, when activated, then the URL becomes `/?filter=overdue` and the home page swaps the default sections for a list of overdue loans — each row uses the LoanRow variant of UX-DR5 with its existing duration color coding
- Given the overdue threshold is changed via `/admin/system` (story 8-5), when the home page is reloaded, then the count reflects the new threshold immediately (read-from-cache pattern via `state.overdue_threshold_days()`)
- Given the query, when computed, then it filters `loans WHERE returned_at IS NULL AND DATEDIFF(NOW(), borrowed_at) > <threshold>` — single round-trip, indexed on `(returned_at, borrowed_at)` if not already
- Given an anonymous user crafts `/?filter=overdue`, when handled, then the filter is ignored (loans are Librarian-gated content)
- Given the StatusMessage empty-state when filter is applied but list is empty, when rendered, then it reuses the StatusMessage component from 9.15 with copy "No overdue loans — well done!" / "Aucun prêt en retard — bien joué !"
- CSP compliance: reuses FilterTag from 9.4, no new inline markup
- i18n: EN + FR for "Overdue loans" / "Prêts en retard"
- Unit tests: query with threshold parameterization; threshold change reflected without restart (uses live `AppSettings`); zero-count hiding
- E2E (librarian): login → `/` → verify Overdue tag with count → click → verify URL `/?filter=overdue` and only overdue loans listed → adjust threshold via `/admin?tab=system` → reload `/` → verify count updated

#### Story 9.6: Indicator — series with gaps
**As a** librarian, **I want** a series-with-gaps tag on the home page, **so that** I can see at a glance how many series are incomplete and plan acquisitions.

**FRs:** FR58 (partial — gaps indicator)
**UX-DRs:** UX-DR4 (reuses FilterTag from 9.4)

**Acceptance Criteria:**
- Given the home page seen by a librarian or admin, when it renders, then the "What needs attention" section additionally displays a "Series with gaps — N" FilterTag where N is the count of active series for which the gap detection logic (Epic 5 story 5-4) reports at least one missing position
- Given the count is zero, when computed, then the tag is hidden (zero-count rule)
- Given the tag is clicked, when activated, then the URL becomes `/?filter=gaps` and the home page swaps the default sections for the list of series with gaps — each row is a SeriesCard (existing component from Epic 5) showing the gap count and a SeriesGapGrid preview (UX-DR16)
- Given the gap-count query, when computed, then it reuses the existing series-with-gaps service function from `src/services/series.rs` (extracted in Epic 5) — no SQL duplication; if the function is private, it is made `pub(crate)` in this story
- Given series of type "open" (no declared total), when evaluated, then they are NEVER counted as having gaps (open series have no defined "completeness")
- Given series of type "closed" with declared total N, when evaluated, then a gap exists if any position 1..N is unowned
- Given an anonymous user crafts `/?filter=gaps`, when handled, then the filter is allowed (series browsing is anonymous-permitted per FR65) — but the FilterTag itself is hidden from anonymous on `/`
- CSP compliance: reuses FilterTag, no new inline markup
- i18n: EN + FR for "Series with gaps" / "Séries incomplètes"
- Unit tests: gap-count query (open vs closed series); zero-count hiding; reuse of existing service function (not a re-implementation)
- E2E (librarian): seed a closed series of 5 with positions 1, 2, 4 owned → login → `/` → verify Series-with-gaps count = 1 → click → verify list shows that series with gap markers at positions 3 and 5

#### Story 9.7: Indicators — recent cataloged + recent returns
**As a** librarian, **I want** to see how many titles I have just cataloged and loans I have just returned, **so that** I can review the most recent activity in one click.

**FRs:** FR58 (partial — recent cataloged + recent returns)
**UX-DRs:** UX-DR4 (reuses FilterTag from 9.4)

**Acceptance Criteria:**
- Given the home page seen by a librarian or admin, when it renders, then the "What needs attention" section displays two additional FilterTags: "Recent cataloged — N" (active titles `created_at >= NOW() - INTERVAL 7 DAY`) and "Recent returns — N" (loans `returned_at >= NOW() - INTERVAL 7 DAY`)
- Given the 7-day window, when computed, then the cutoff is hardcoded in v1 (not admin-configurable per scope freeze) — documented in CLAUDE.md as a known constant; if the user later requests configurability, it becomes a settings story
- Given a count is zero, when computed, then that tag is hidden (zero-count rule)
- Given "Recent cataloged" is clicked, when activated, then the URL becomes `/?filter=recent-cataloged` and the home page swaps to a TitleCard list ordered by `created_at DESC` within the 7-day window
- Given "Recent returns" is clicked, when activated, then the URL becomes `/?filter=recent-returns` and the home page swaps to a list of loans (LoanRow) ordered by `returned_at DESC` within the 7-day window
- Given anonymous users craft these URLs, when handled, then the filter is ignored (recent activity is Librarian-gated)
- Given the section ordering, when all 5 tags are rendered together, then the visual order is: Unshelved → Overdue → Series with gaps → Recent cataloged → Recent returns (priority by actionability — "needs action" before "review")
- CSP compliance: no new inline markup
- i18n: EN + FR for "Recent cataloged" / "Catalogués récemment", "Recent returns" / "Retours récents"
- Unit tests: 7-day cutoff query for both indicators; zero-count hiding; tag ordering across all 5 indicators
- E2E (librarian): seed a title created today + a loan returned today → login → `/` → verify both tags present → click each → verify the respective filtered list

#### Story 9.8: Loan status role-aware on volume detail
**As an** anonymous user, **I want** to see whether a volume is on loan without seeing the borrower's name, **so that** privacy is preserved while I can still tell whether the item is currently available.

**FRs:** FR59

**Acceptance Criteria:**
- Given the volume row on `/title/:id` (or any volume-detail rendering), when an anonymous user views it, then the loan status displays as "On loan" / "En prêt" with no borrower name, no borrower link, and no return-date hint
- Given the same view, when a librarian or admin views it, then the loan status displays "On loan to {borrower name} since {date}" / "En prêt à {nom} depuis le {date}" with the borrower name as a clickable link to `/borrower/:id`
- Given a volume that is not on loan, when rendered, then the same field shows the existing VolumeBadge (UX-DR15) for shelved / unshelved — unchanged behavior for any role
- Given the templating, when factored, then the role-aware split lives in a single shared partial (`components/loan_status_badge.html`) parameterized by `role` so any caller (volume row, title detail, search result) renders consistently — no duplicated role check across templates
- Given the SQL that drives volume detail, when fetching loan info, then for an anonymous request the query SELECTs only the existence of an active loan + `borrowed_at` (no JOIN to `borrowers`); for librarian/admin the JOIN is added — minimizes data leak surface
- Given the role split, when tested, then the rendered HTML for an anonymous request is byte-asserted to NOT contain the borrower's name (regression guard against accidental over-rendering)
- CSP compliance: no inline markup
- i18n: EN + FR for both role paths
- Unit tests: anonymous query path returns no borrower data; librarian query path returns borrower data; component parameterization renders correct variant per role; HTML-name-leak regression guard
- E2E: seed a volume with an active loan to "Alice" → anonymous → `/title/<id>` → verify "On loan" without "Alice" appearing anywhere in the HTML → login as librarian → reload → verify "On loan to Alice" with borrower link

#### Story 9.9: Home page scanner detection state machine
**As a** librarian on the home page, **I want** the search field to distinguish between human typing (search) and a barcode-scanner burst (scan with intent to navigate), **so that** I can scan from the home page and land on the right page without manually navigating to `/catalog` first.

**UX-DRs:** UX-DR26

**Acceptance Criteria:**
- Given the home page search field, when it receives input, then a 4-state machine governs behavior: IDLE (no recent input), DETECTING (input started, deciding scanner-vs-typing), SEARCH_MODE (typing pace confirmed, debounced search active), SCAN_PENDING (scanner burst detected, awaiting submit)
- Given two independent timers, when the state machine runs, then `scanner_burst_threshold` (default 50ms inter-keypress, hardcoded in v1) classifies a burst, and `search_debounce_delay` (default 150ms after last keypress) triggers as-you-type search; both are JS-side constants documented in `static/js/home-scanner.js` (new module) or the existing `scan-field.js` (extension)
- Given DETECTING is entered on the first keypress, when subsequent keypresses arrive within the burst threshold, then the state advances to SCAN_PENDING; if instead the gap between keypresses exceeds the burst threshold, then the state advances to SEARCH_MODE
- Given SCAN_PENDING is reached and an Enter or final keypress lands within the burst window, when handled, then the input is submitted to the server scan-handler which decides the destination based on prefix detection: ISBN known → `/title/:id`, V-code known → `/volume/:id` (or volume detail), L-code known → `/location/:id`, unknown → redirect to `/catalog?code=<value>` so the cataloging workflow takes over (no creation logic on `/`)
- Given SEARCH_MODE is reached, when input continues, then debounced HTMX as-you-type search runs against the existing catalog search endpoint (Epic 1) and renders results inline below the search field
- Given the user clears the input or blurs the field, when the state machine resets, then it returns to IDLE; the next keypress restarts at DETECTING
- Given the state machine and the existing focus dual mechanism (UX-DR25 `focus.js`), when modeled, then they coexist without cycle (focus.js maintains focus, scanner state machine classifies input — orthogonal concerns)
- Given prefers-reduced-motion or screen-reader users, when interacting, then the state machine still works (it is purely keystroke-timing based, not animated); visual hints are aria-live polite announcements
- CSP compliance: state machine logic ships in an external JS module — no inline scripts
- i18n: EN + FR for any user-facing copy ("Searching..." / "Recherche...", "Scanning..." / "Scan détecté...")
- Unit tests (JS via the existing testing harness): timer thresholds; state transitions for each input pattern (slow typing, scanner burst, mixed); reset on clear/blur
- E2E: home page → simulate scanner burst (helper `simulateScan` from `tests/e2e/helpers/scanner.ts`) of an unknown ISBN → verify redirect to `/catalog?code=...` → home page again → simulate human typing → verify SEARCH_MODE results appear inline → clear input → verify reset

#### Story 9.10: Modal component foundation + migration #1 (delete borrower)
**As the** project maintainer, **I want** a CSP-clean Modal component with focus trap, scanner-guard integration, and 4 destructive variants, plus the first concrete migration (delete borrower) to prove it in production, **so that** subsequent migrations are mechanical and the UX-DR8 contract is exercised end-to-end.

**UX-DRs:** UX-DR8 (foundation + 1st migration)

**Acceptance Criteria:**
- Given the Modal component, when factored, then it lives at `components/modal.html` with parameters: variant (`delete` / `delete-forever` / `remove` / `warning`), title, body (HTML-escaped), confirm-label, cancel-label, action-url, action-method (`DELETE` / `POST`); rendered as a `<dialog>` element with `aria-modal="true"`
- Given the Modal opens, when triggered (via an HTMX `hx-get` that swaps the modal slot, or a click on a `data-modal-trigger` button), then keyboard focus moves to the Cancel button (UX-DR8 default — Cancel never destroys), Tab cycles within the modal only (focus trap), Escape closes the modal restoring focus to the trigger
- Given the scanner-guard from story 7-5 is in effect, when the modal is open (`dialog[open]`, `aria-modal="true"`), then printable keystrokes are routed to the modal's focused text input (if any) or are blocked — never leaking to a background scan field
- Given the modal background, when the modal is open, then background interactive elements get `tabindex="-1"` and `aria-hidden="true"` (focus + AT exclusion) and page scroll is locked
- Given the Confirm button, when activated, then it submits the action via HTMX (`hx-{method}` on the button), the modal closes on success, and a FeedbackEntry is rendered via the standard pipeline (`HtmxResponse` with OOB swaps)
- Given `templates/pages/borrower_detail.html` line 27 (delete borrower), when migrated, then the existing `<button hx-delete=".." hx-confirm="..">` is replaced by a `<button data-modal-trigger=".." data-variant="delete">` that opens a Modal of variant `delete` with copy "Delete borrower {name}? This will move the record to Trash." / "Supprimer l'emprunteur {nom} ? L'enregistrement sera déplacé vers la corbeille." — the `hx-confirm` attribute is removed from this template
- Given the audit allowlist `ALLOWED_HX_CONFIRM_SITES` in `src/templates_audit.rs`, when this story commits, then the entry `("templates/pages/borrower_detail.html", 2)` becomes `("templates/pages/borrower_detail.html", 1)` (the second `hx-confirm=` is the return-loan one, migrated by 9.11) — total grandfathered count goes from 6 to 5
- Given the Modal component, when reusable across all 4 variants, then a smoke unit test validates the rendering of each variant; a JS unit test asserts the focus-trap behavior (Tab cycles, Shift+Tab cycles backwards, focus does not escape)
- Given the existing E2E for borrower deletion (Epic 4), when re-run after migration, then it passes with at most a selector update (server contract DELETE `/borrower/:id` is unchanged)
- CSP compliance: Modal uses `<dialog>` + `data-*` attributes for triggering, no `onclick=`, no inline `style`; CSS-only animations
- i18n: EN + FR for default cancel/confirm labels and the borrower-delete copy
- Unit tests: variant rendering (4 variants); focus trap; Escape closes; scanner-guard integration (a printable burst while modal is open does not reach `#scan-field`)
- E2E: librarian → `/borrower/:id` → click "Delete" → verify Modal opens with focus on Cancel → press Escape → verify closes → click "Delete" again → click Confirm → verify borrower soft-deleted, FeedbackEntry rendered, redirect to /borrowers list; verify the audit test (`cargo test hx_confirm_matches_allowlist`) passes after the migration

#### Story 9.11: Migrate hx-confirm — return loan (loans.html + borrower_detail.html)
**As the** project maintainer, **I want** the two "return loan" confirmation flows (on `/loans` and on borrower detail) migrated from `hx-confirm=` to the Modal component, **so that** the return-loan UX is consistent with the destructive-action pattern and two grandfathered sites are removed in lockstep.

**UX-DRs:** UX-DR8 (migration #2)

**Acceptance Criteria:**
- Given `templates/pages/loans.html` line 123 (`hx-confirm="{{ confirm_label }}"`), when migrated, then it becomes a `data-modal-trigger` button using Modal variant `warning` (return is reversible — the volume can be re-loaned — so this is `warning`, not `delete`); the action remains the existing POST that closes the loan
- Given `templates/pages/borrower_detail.html` line 72 (the second "return loan" confirmation), when migrated, then the same Modal variant `warning` is applied with identical copy
- Given the two migrations share identical copy, when factored, then the Modal trigger pattern is the same (no copy-pasted HTML); the variant + i18n keys are identical across both files
- Given `ALLOWED_HX_CONFIRM_SITES`, when updated, then `("templates/pages/loans.html", 1)` is removed entirely (count → 0, allowlist entry deleted) and `("templates/pages/borrower_detail.html", 1)` is removed (the only remaining occurrence — delete-borrower — was already removed by 9.10, so `borrower_detail.html` exits the allowlist completely); remaining grandfathered sites: 3 (`contributor_detail.html`, `series_detail.html`, `admin_users_row.html`)
- Given the Modal copy for return, when rendered, then EN copy is "Mark loan as returned? The volume will be available again." / FR "Marquer le prêt comme retourné ? Le volume redevient disponible."
- Given the existing E2E for loan-return on `/loans`, when re-run, then it passes (server contract unchanged); same for borrower-detail return flow
- CSP compliance: no new inline markup, reuses 9.10 component
- i18n: EN + FR for return-loan modal copy
- Unit tests: audit test passes with updated allowlist; Modal variant-warning rendering
- E2E: librarian → `/loans` → click "Return" on a loan → verify Modal opens with `warning` variant → confirm → verify loan returned and feedback rendered; same flow from `/borrower/:id` → verify identical behavior

#### Story 9.12: Migrate hx-confirm — delete contributor
**As the** project maintainer, **I want** the delete-contributor flow migrated from `hx-confirm=` to the Modal component, **so that** the destructive-action pattern is enforced and one more grandfathered site is removed.

**UX-DRs:** UX-DR8 (migration #3)

**Acceptance Criteria:**
- Given `templates/pages/contributor_detail.html` line 15 (`<button hx-delete="..." hx-confirm="..." ...>`), when migrated, then it becomes a `data-modal-trigger` button using Modal variant `delete`; the existing FR54 protection (cannot delete a contributor with active title references) remains server-side and still returns 409 Conflict on attempt
- Given the Modal copy, when rendered, then EN copy is "Delete contributor {name}? Linked titles will lose this contributor unless re-assigned." / FR "Supprimer le contributeur {nom} ? Les titres liés perdront ce contributeur sauf s'il est réassigné."
- Given `ALLOWED_HX_CONFIRM_SITES`, when updated, then `("templates/pages/contributor_detail.html", 1)` is removed (count → 0); remaining grandfathered sites: 2 (`series_detail.html`, `admin_users_row.html`)
- Given the existing E2E for contributor delete, when re-run, then it passes (server contract unchanged)
- CSP compliance: no new inline markup
- i18n: EN + FR for delete-contributor modal copy
- Unit tests: audit test passes with updated allowlist
- E2E: librarian → `/contributor/:id` (no title references) → click "Delete" → Modal opens → confirm → verify soft-deleted, redirect; same with active references → verify 409 feedback (no Modal regression on the conflict path)

#### Story 9.13: Migrate hx-confirm — delete series
**As the** project maintainer, **I want** the delete-series flow migrated from `hx-confirm=` to the Modal component, **so that** the destructive-action pattern is enforced and one more grandfathered site is removed.

**UX-DRs:** UX-DR8 (migration #4)

**Acceptance Criteria:**
- Given `templates/pages/series_detail.html` line 35, when migrated, then it becomes a `data-modal-trigger` button using Modal variant `delete`; existing protections (cannot delete a series with assigned titles, or whatever Epic 5 enforces) remain server-side
- Given the Modal copy, when rendered, then EN copy is "Delete series {name}? Assigned titles must be re-attached or detached first." / FR "Supprimer la série {nom} ? Les titres associés doivent être détachés ou réaffectés au préalable."
- Given `ALLOWED_HX_CONFIRM_SITES`, when updated, then `("templates/pages/series_detail.html", 1)` is removed (count → 0); remaining grandfathered sites: 1 (`admin_users_row.html`)
- Given the existing E2E for series delete, when re-run, then it passes
- CSP compliance: no new inline markup
- i18n: EN + FR for delete-series modal copy
- Unit tests: audit test passes with updated allowlist
- E2E: librarian → `/series/:id` (empty series) → "Delete" → Modal → confirm → verify soft-deleted; with assigned titles → verify 409 feedback

#### Story 9.14: Migrate hx-confirm — admin user deactivation (final cleanup)
**As the** project maintainer, **I want** the admin-user-deactivate flow migrated from `hx-confirm=` to the Modal component, **so that** UX-DR8 is fully implemented and the grandfathered allowlist is empty — the constraint becomes "no `hx-confirm=` anywhere in templates."

**UX-DRs:** UX-DR8 (final migration)

**Acceptance Criteria:**
- Given `templates/fragments/admin_users_row.html` line 23, when migrated, then the deactivation button becomes a `data-modal-trigger` using Modal variant `delete`; the existing self-deactivate guard + last-active-admin guard logic (story 8-3) is preserved server-side
- Given the Modal copy, when rendered, then EN copy is "Deactivate user {username}? They will be logged out immediately and cannot log back in until reactivated." / FR "Désactiver l'utilisateur {nom} ? Sa session sera fermée immédiatement et il ne pourra plus se reconnecter avant réactivation."
- Given `ALLOWED_HX_CONFIRM_SITES`, when updated, then `("templates/fragments/admin_users_row.html", 1)` is removed and the constant becomes an empty slice `&[]`; the test continues to fail on any new `hx-confirm=` in templates (the allowlist mechanism stays as a safety net for the future, just empty in steady state)
- Given the audit doc-comment in `src/templates_audit.rs`, when updated, then it reflects the new state ("All destructive actions use the UX-DR8 Modal component — no `hx-confirm=` anywhere"), removing the "five grandfathered sites" wording introduced in story 7-5
- Given the CLAUDE.md "Modal scanner-guard invariant" section, when updated, then the line "the allowlist is frozen at 5 grandfathered sites … and only changes through explicit review" becomes "the allowlist is empty post Epic 9 — any new `hx-confirm=` is BLOCKED outright by `templates_audit.rs`"
- Given the existing 8-3 E2E for admin user deactivation, when re-run, then it passes (server contract + guards unchanged)
- CSP compliance: no new inline markup
- i18n: EN + FR for deactivate-user modal copy
- Unit tests: audit test passes with empty allowlist; `ALLOWED_HX_CONFIRM_SITES` is `&[]`
- E2E: admin → `/admin?tab=users` → "Deactivate" on a librarian → Modal → confirm → verify user deactivated and session killed; attempt self-deactivate → verify 409 (Modal closed, FeedbackEntry shown — no regression of the 8-3 guards)

**Out of scope (explicit):** removing the `hx-confirm` audit infrastructure itself — the test stays in place as a permanent CSP-discipline guard; only the allowlist contents are emptied.

#### Story 9.15: StatusMessage — empty states (encouraging, role-aware)
**As any** user, **I want** clear, encouraging empty-state messages on every list / search / dashboard view, **so that** an empty result feels like a starting point, not a dead end.

**UX-DRs:** UX-DR13 (empty states)

**Acceptance Criteria:**
- Given the StatusMessage component, when factored, then it lives at `components/status_message.html` parameterized by: variant (`empty` / `info`), heading, body (HTML-escaped), CTA label (optional), CTA URL (optional), CTA role-gate (optional: `librarian` / `admin` to suppress for anonymous)
- Given a list view that has zero items, when rendered, then it shows a StatusMessage with copy tailored per surface: empty catalog → "No titles yet — start by scanning a barcode." / "Aucun titre pour l'instant — commencez par scanner un code-barres."; empty loans (librarian) → "No active loans" / "Aucun prêt en cours"; empty borrowers → "No borrowers yet" / "Aucun emprunteur"; empty series → "No series yet" / "Aucune série"
- Given the empty state has a CTA, when rendered, then the CTA shows only if the user has the role to act (librarian/admin can "Start cataloging" → `/catalog`; anonymous sees only the message, no CTA)
- Given the encouraging tone, when copy is written, then no negative phrasing ("nothing found", "no data", "no results") — instead inviting verbs ("Start", "Add", "Scan", "Try a different search")
- Given a search returns zero results, when rendered, then the StatusMessage adapts: "No matches for '{query}' — try a broader term or scan a barcode." / "Aucun résultat pour « {query} » — essayez un terme plus large ou scannez un code-barres."
- Given the StatusMessage variant `empty`, when styled, then it uses the calm, non-alarming visual treatment from UX-DR24 (warm stone neutral, illustrative icon if any — no red, no warning amber)
- Given anonymous + librarian role-aware CTA paths, when tested, then anonymous never sees a CTA that would link to a Librarian-gated route
- Given pages covered, when audited, then the following surfaces emit StatusMessage on empty (this is the contract): `/catalog` (zero titles), `/loans` (zero active), `/borrowers`, `/series`, `/contributors`, `/title/:id` no volumes, `/borrower/:id` no loan history, `/?filter=...` filtered home page with zero matches, search-no-results
- CSP compliance: component uses CSS classes only
- i18n: EN + FR for every copy variant emitted; i18n key naming follows `empty.<surface>` (e.g., `empty.catalog`, `empty.loans`)
- Unit tests: component rendering across variants; role-gating of CTA; HTML escaping of body
- E2E: anonymous → `/catalog` with empty DB → verify StatusMessage with no CTA; login as librarian → `/catalog` (still empty) → verify StatusMessage with "Start cataloging" CTA → click → verify navigates to `/catalog` with focused scan field

#### Story 9.16: StatusMessage — connection-lost overlay
**As any** user, **I want** a clear overlay when the server connection is lost, **so that** I know my actions are not being saved and can recover when connectivity returns.

**UX-DRs:** UX-DR13 (connection-lost overlay)

**Acceptance Criteria:**
- Given the application loads its base layout, when included, then a hidden `<div id="connection-lost-overlay" role="alert" aria-live="assertive" aria-atomic="true">` is present in `layouts/base.html`, with a "Connection lost" / "Connexion perdue" heading, body copy "Trying to reconnect..." / "Tentative de reconnexion en cours...", and a "Retry now" / "Réessayer" button
- Given an HTMX request fails with a network error (`htmx:sendError` event — server unreachable, NOT a 4xx/5xx), when caught by `static/js/connection-monitor.js` (new module), then the overlay is shown by toggling its open/hidden state — visually a fixed full-viewport semi-transparent overlay
- Given the overlay is shown, when a periodic health-check timer (5s interval) issues a `GET /health` (existing endpoint, exempt from CSRF / auth / setup-gate), then on success the overlay is dismissed automatically with a brief "Connection restored" / "Connexion rétablie" toast
- Given the user clicks "Retry now", when handled, then the health check is fired immediately (resets the timer); on success the overlay closes; on failure the overlay stays
- Given a 4xx / 5xx response (server reachable but errored), when received, then the overlay is NOT shown (these are application errors, handled by FeedbackEntry); the overlay is strictly for `htmx:sendError` (network failure) per UX-DR27 contract
- Given an aria-live assertive surface, when the overlay shows, then screen readers announce immediately (assertive priority)
- Given the connection is lost during a scan loop, when the overlay is shown, then the scan field is disabled (`disabled` attribute) so subsequent scans don't queue blind, and dismissal restores focus + enabled state
- Given the prefers-reduced-motion media query, when honored, then the overlay appears/disappears without transition; otherwise a 200ms fade is allowed
- CSP compliance: overlay markup is in `base.html`, JS is in an external module, no inline handlers
- i18n: EN + FR for all overlay copy and toast
- Unit tests (JS): overlay show/hide on simulated `htmx:sendError`; health-check polling; retry button; scan field disable/enable
- E2E: load app → simulate network drop (Playwright `--offline` or `page.context().setOffline(true)`) → trigger an HTMX action → verify overlay appears with assertive aria-live → restore network → verify overlay auto-dismisses within 5s + "Connection restored" toast

#### Story 9.17: NavBar — hamburger menu + scanner auto-close
**As a** user on a tablet or mobile device, **I want** the navigation bar to collapse into a hamburger menu, and any open menu to auto-close when a scanner burst arrives, **so that** the menu does not interfere with cataloging on small screens.

**UX-DRs:** UX-DR6 (partial — hamburger + scanner auto-close)

**Acceptance Criteria:**
- Given a viewport width below the desktop breakpoint (per UX-DR24: < 1024px), when the navbar renders, then the inline link list collapses into a hamburger button (☰ icon, `aria-label="Open menu"` / "Ouvrir le menu") at the right of the brand
- Given the hamburger is clicked or activated via Enter/Space, when toggled, then a `<dialog>` or accessible disclosure panel opens listing the navigation links vertically; `aria-expanded` toggles on the trigger
- Given the panel is open, when the user clicks outside it OR presses Escape OR clicks a link, then the panel closes; focus returns to the hamburger trigger
- Given the panel is open and the user starts a scanner burst (multiple keystrokes within `scanner_burst_threshold` from 9.9), when detected by an extension to `scanner-guard.js`, then the panel auto-closes immediately and the keystrokes are routed to the scan field if any (or just dismissed if no scan target on the current page)
- Given the desktop breakpoint (≥ 1024px), when the navbar renders, then the hamburger is hidden and the inline link list is shown — same links, same active-page indicator (existing Epic 1 nav bar)
- Given the panel uses a `<dialog>` element, when implemented, then focus is trapped inside it (reuse the same focus-trap helper as Modal from 9.10); Escape closes
- Given a route change (HTMX `hx-push-url` or full page nav), when the URL changes, then the panel closes if open
- Given the role-based link visibility logic, when applied (already in the existing nav), then it still works inside the hamburger panel — no role-logic regression
- CSP compliance: hamburger logic in `static/js/nav.js` (new) or `mybibli.js` extension, no inline handlers; visual states use Tailwind responsive classes (`md:hidden`, `lg:flex`, etc.)
- i18n: EN + FR for hamburger label and panel heading (if any)
- Unit tests (JS): toggle on click; close on outside click; close on Escape; close on link click; close on scanner burst (mock burst, verify `[open]` removed)
- E2E: tablet viewport → load app → verify hamburger visible, links collapsed → click hamburger → verify panel opens, focus inside → click a link → verify navigates and panel closed; tablet → open panel → simulate scanner burst → verify panel closes; desktop viewport → verify hamburger hidden, links inline

#### Story 9.18: NavBar — role-based visibility polish
**As any** user, **I want** the navigation links to reflect exactly what my role can do, **so that** the navigation is honest about what is accessible and the UI does not show dead-end links.

**UX-DRs:** UX-DR6 (role visibility polish — completion of Epic 1's basic nav)

**Acceptance Criteria:**
- Given the nav bar (desktop or hamburger), when rendered for an anonymous user, then the visible links are exactly: Home (/), Catalog (read-only), Locations (read-only), Series (read-only), Sign in (/login), Theme toggle, Language toggle — NO Loans, NO Borrowers, NO Admin, NO Sign out
- Given the nav bar, when rendered for a librarian, then the visible links are: Home, Catalog, Loans, Borrowers, Theme, Language, Sign out — NO Admin
- Given the nav bar, when rendered for an admin, then the visible links are: Home, Catalog, Loans, Borrowers, Admin, Theme, Language, Sign out (all links)
- Given a role downgrade (e.g., admin demoted to librarian by another admin via 8-3), when the next page is rendered, then the nav reflects the new role on the very next request — no stale "Admin" link from a cached template
- Given the existing nav-bar template (`components/nav_bar.html`) with role conditionals, when audited in this story, then any inconsistencies (e.g., a link visible to librarian but routing to a 403) are corrected; the audit is documented in the story spec
- Given the active-page indicator from Epic 1, when rendered, then it works inside the hamburger panel (9.17) too — the same `current_page` value drives both desktop and mobile presentations
- Given accessibility, when the nav renders, then it uses `<nav aria-label="Main navigation">`, links are real `<a href>` elements (no JS-only navigation), and the active page link has `aria-current="page"`
- Given Sign out, when present, then it's the POST form variant from story 8-2 (CSRF-protected) — no GET `/logout` link; this is a re-verification not a change
- CSP compliance: nav already CSP-clean from Epic 1, no new inline markup
- i18n: EN + FR for every nav label (already largely in place — this story verifies completeness across all 3 roles)
- Unit tests: render nav bar HTML for each role and assert exact link list; active-page rendering; `aria-current` on the matched link
- E2E: anonymous → load any page → verify exact nav link list; login as librarian → verify exact list; promote a user to admin → verify Admin link appears; demote → verify Admin link gone

#### Story 9.19: Contextual help — tooltips, help icons, aria-describedby
**As any** user encountering a non-obvious form field or interactive element, **I want** a discoverable tooltip or help icon that explains it, **so that** I do not have to consult docs or guess.

**FRs:** FR83

**Acceptance Criteria:**
- Given the Tooltip component, when factored, then it lives at `components/tooltip.html` and renders a small `<button type="button" class="help-icon" aria-describedby="tip-{id}" aria-label="Help: {summary}">?</button>` plus a hidden `<span role="tooltip" id="tip-{id}">{full text}</span>`; show on hover, focus, or tap (touch); Escape dismisses if focus-shown
- Given the help-icon-trigger pattern, when extended for placeholder-only hints, then a parallel `placeholder=` + `aria-describedby` pattern is documented for inputs that don't need a clickable icon (e.g., the scan field placeholder is sufficient — no help icon there)
- Given the form fields enumerated in this story, when rendered, then each has either a tooltip icon or aria-describedby pointing to inline help text. Coverage list (this is the contract for "complete" — anything else is a follow-up):
  - **/catalog scan field**: aria-describedby explaining accepted prefixes (ISBN/V-code/L-code) — placeholder + tooltip-on-focus, no icon
  - **Volume condition state** (loan + edit forms): tooltip explaining the configured states and the `loanable` flag impact
  - **Series type (open / closed)**: tooltip explaining gap detection only applies to closed series with declared total
  - **Overdue threshold** (`/admin?tab=system`): tooltip explaining computation cutoff behavior
  - **Provider API keys** (`/admin?tab=system`): tooltip explaining "leave blank to skip provider"
  - **First-launch wizard** (each step input): tooltip explaining what's being asked and what happens if skipped
  - **Search field on `/`**: aria-describedby explaining "Type to search, scan a barcode to navigate"
  - **Borrower contact fields**: tooltip on phone/email explaining optional, no validation beyond format
- Given Tooltip on touch devices, when tapped, then it toggles open and stays open until tapped outside or another tooltip is opened
- Given prefers-reduced-motion, when honored, then no fade-in transitions; tooltip appears/disappears instantly
- CSP compliance: tooltip toggle in `static/js/tooltip.js` (new), no inline handlers; visual styles via Tailwind classes
- i18n: EN + FR for every help-text string emitted; the i18n key naming follows the convention `help.<surface>.<field>` (e.g., `help.catalog.scan-field`, `help.admin.system.overdue-threshold`) for traceability
- Unit tests (JS): toggle on click; close on outside click; close on Escape; aria-describedby linkage
- E2E: navigate each surface in the coverage list → hover/focus the help icon → verify tooltip text appears in the correct language → press Escape → verify dismissed; tablet → tap help icon → verify toggle behavior

#### Story 9.20: Keyboard shortcuts complete + cheat-sheet dialog
**As a** keyboard-driven librarian, **I want** consistent keyboard shortcuts during the scan workflow plus a discoverable "?" cheat sheet, **so that** I can move at speed without reaching for the mouse.

**FRs:** FR84

**Acceptance Criteria:**
- Given the existing global shortcut Ctrl+K / Cmd+K (Epic 1 — focus scan field on `/catalog`), when this story extends shortcuts, then the following are added globally (ignored when typing in non-scan inputs unless explicitly Esc-aware): `?` (open cheat-sheet dialog), `Esc` (close any open modal / cheat-sheet / focused dropdown), `g` then `c` (go to catalog), `g` then `l` (go to loans, librarian only), `g` then `h` (go to home), `g` then `b` (go to borrowers, librarian only), `g` then `a` (go to admin, admin only) — chord pattern with 800ms timeout
- Given the cheat-sheet dialog, when opened via `?`, then it lists every active shortcut grouped by category (Navigation / Catalog / Modal / Search) — only shortcuts the user has access to (no admin shortcuts for librarian)
- Given the dialog uses `<dialog>` + focus trap (reusing Modal infrastructure from 9.10), when opened, then Escape closes; clicking outside closes
- Given the user is typing in a text input, when a shortcut key is pressed, then the global shortcut does NOT fire (e.g., `?` typed in a search box stays as text); the only exception is Esc (always handled, since it's the universal "escape from this context" key)
- Given the chord pattern (`g` then `c`), when implemented, then the first key starts a 800ms window during which the second key triggers the action; if the window expires or any other key is pressed, the chord is cancelled
- Given prefers-reduced-motion, when honored, then no animated dialog open; instant reveal
- Given the cheat-sheet dialog has a "?" affordance, when discoverable, then a small footer link on every page reads "Press `?` for shortcuts" / "Appuyez sur `?` pour les raccourcis"
- CSP compliance: shortcut handler in `static/js/shortcuts.js` (new), no inline handlers; uses delegated `keydown` listener on `document`
- i18n: EN + FR for cheat-sheet content and footer link
- Unit tests (JS): each shortcut fires when not in input; ignored when in input; chord timeout cancels; role-gated shortcuts respect role; cheat-sheet renders correct subset per role
- E2E: anonymous → press `?` → verify cheat-sheet limited to anonymous shortcuts (no `g l`, no `g a`); login as librarian → press `?` → verify additional shortcuts; type `g` then `c` → verify navigates to `/catalog`; press Esc → verify dialog closes; focus a search input, type `?` → verify dialog does NOT open

#### Story 9.21: Responsive per-page layouts
**As a** user on a tablet or mobile device, **I want** each page to adapt its layout to the viewport, **so that** the most important elements are reachable and usable without horizontal scrolling.

**UX-DRs:** UX-DR28

**Acceptance Criteria:**
- Given the breakpoints from UX-DR24 (mobile < 768, tablet 768–1023, desktop ≥ 1024), when each surface adapts, then the following per-page rules apply:
  - `/catalog`: tablet — feedback list moves above the scan field (so virtual keyboard does not obscure it); mobile — feedback list is collapsible (latest entry visible, "show more" expands)
  - `/loans`: tablet — DataTable hides "Created date" + "Borrowed_at" columns, shows only Volume, Borrower, Duration, Action; mobile — DataTable becomes a card list (one card per loan with full info stacked)
  - `/borrowers`: similar DataTable → card transformation on mobile
  - `/title/:id`: tablet — volumes table responsive column hiding; mobile — volumes become a card list
  - `/`: tablet — dashboard sections stack vertically; mobile — same with reduced padding
  - `/admin`: tablet — tabs wrap to two rows if needed; mobile — tabs become a select dropdown (single visible tab name + chevron)
- Given the responsive transformations, when implemented, then they use Tailwind responsive prefixes (`md:hidden`, `lg:table-cell`, etc.) only — no JavaScript layout switching, so the layout is correct on initial server render (no flash of wrong layout)
- Given the DataTable card-on-mobile transformation, when implemented, then the existing DataTable component (UX-DR5) gains a `mobile-cards` variant prop (or a sibling rendering) that emits `<dl>`-based card markup; the same data, the same sorting, the same pagination work in card mode
- Given orientation changes (landscape → portrait on tablet), when triggered, then the layout updates without a page reload (CSS-driven); no JS event listener required
- Given the print stylesheet from UX-DR19, when honored, then it remains compatible — printable views are not affected by mobile layouts
- Given prefers-reduced-motion + reduced-data, when honored, then no entrance animations on layout transitions
- CSP compliance: pure CSS transformations, no inline styles
- i18n: every label that adapts (e.g., "Show more" on mobile catalog feedback collapse) has EN + FR keys
- Unit tests: snapshot rendering of each surface at 3 viewport widths (mobile / tablet / desktop) — snapshots assert the presence of expected responsive class hints
- E2E: each viewport (mobile 375px, tablet 768px, desktop 1280px) → load each surface in the coverage list → verify the expected layout transformation applies (key elements visible, no horizontal scroll, columns collapsed/expanded correctly)

#### Story 9.22: WCAG 2.2 AA — final audit + axe-core full coverage
**As the** project maintainer, **I want** every page in the app to pass WCAG 2.2 AA via automated axe-core checks in CI plus verified manual contrast/keyboard audits, **so that** the accessibility commitment from the project brief is closed end-to-end and regressions are caught on every PR.

**UX-DRs:** UX-DR29 (finalization)

**Acceptance Criteria:**
- Given the existing axe-core helper in `tests/e2e/helpers/accessibility.ts`, when extended, then a new spec `tests/e2e/specs/accessibility-full.spec.ts` iterates over every URL in a list (`/`, `/catalog`, `/loans`, `/borrowers`, `/title/:id`, `/borrower/:id`, `/contributor/:id`, `/series/:id`, `/setup`, `/login`, `/admin?tab=health`, `/admin?tab=users`, `/admin?tab=reference_data`, `/admin?tab=trash`, `/admin?tab=system`) and runs axe-core's `runOnly: ['wcag2a', 'wcag2aa', 'wcag22aa']` configuration, asserting zero violations
- Given a violation is found, when it surfaces, then the test fails with the violation rule id, target selector, and the failing element's accessible name — the developer can copy-paste the failing nodes from the CI log
- Given keyboard-only navigation is verified, when audited, then a manual checklist is added to `docs/accessibility-audit.md` covering: skip-link presence on every page, focus visible on every focusable element (UX-DR24 token), focus order matches visual order, all interactive elements reachable, modal/dialog focus traps work, scan field stays focused after submit
- Given color contrast is verified, when audited, then the audit produces a section in the same doc with: every text/background pairing measured (foreground/background hex + computed ratio), every pairing ≥ 4.5:1 for normal text and ≥ 3:1 for large text — both light and dark themes; flagged failures are filed as separate GitHub Issues (label `type:bug`) if found
- Given screen reader smoke-tests are documented, when audited, then a section walks through one critical journey (cataloging a title) with VoiceOver / NVDA notes — what each landmark is announced as, what each scan-feedback entry sounds like with aria-live polite, what the modal sounds like with `aria-modal`
- Given the CI integration, when the new axe-core spec runs, then it is added to the `e2e` job; it must pass for the PR to merge (gate); existing axe-core spot tests are kept (no regression in coverage)
- Given the audit doc is signed, when complete, then the project README's Accessibility section links to `docs/accessibility-audit.md` and states "WCAG 2.2 AA verified at Epic 9 close — see audit doc for evidence"
- Given the future contract, when established, then any new page added after Epic 9 must include itself in the axe-core URL list — this is enforced by a `templates_audit.rs` test that walks `src/routes/` for handlers returning HTML and asserts they are in the URL list (or explicitly opted out with a doc-commented reason)
- CSP compliance: no template changes in this story (verification-only); any failing surface gets a follow-up issue rather than an in-story fix unless it is < 30min trivial
- i18n: EN + FR for any new copy in the audit doc + README
- Unit tests: the URL list is loaded from a single source of truth (no duplicated lists between the spec and a registry); the `templates_audit.rs` regression test detects a new handler not in the URL list
- E2E smoke (Foundation Rule #7, Epic 9 closure): the new accessibility-full spec runs in CI on PR; the run passes locally + in CI; manual sign-off doc is committed to the repo

### Epic 10: Mobile UX & sécurité closeout

Mobile-first responsive UX completed per UX-DR28 (DataTable → card list, admin tabs → dropdown). End-to-end accessibility coverage extended to entity-detail routes. CSRF rejection + mobile logout UX gaps closed. Long-deferred CSRF + cookie hardening dossier formalized via auth-threat-model doc — finally clears the four-deferral chain from Epic 1 / 5 / 7 / 8.

**FRs:** (none — refinements of FR55-FR59 / FR83-FR84 from Epic 9)
**UX-DRs:** UX-DR28 (complete — mobile DataTable card mode + admin-tab dropdown), UX-DR8 (complete — modal anonymous redirect surface preservation, optional carryover from KF #133)
**ARs:** AR20 (CSRF synchronizer token — threat-model addendum)
**NFRs:** NFR12 (a11y), NFR3 (CSP unchanged)

**Scope note — what this epic is and is not.** Epic 10 is *closeout*, not new surface: every story is grounded in a GitHub issue from the post-Epic-9 review pass (#159 / #160 / #162 / #45) or in a deferral chain that the user explicitly called out as needing to close (#17). No new feature lands. No new database column. No new dependency. The success criterion is *empty open medium-severity issue list*, not "did we add anything."

**Sequencing.** 10.1 (docs-only, zero blast radius) → 10.2 (middleware UX, exercised behind the existing CSRF chain) → 10.3 + 10.4 (mobile UX, independent surfaces) → 10.5 (a11y test infra, may surface follow-ups).

**Stories:**

#### Story 10.1: auth-threat-model doc — formalize the single-tenant posture (closes #17)
**As an** operator running mybibli on a household NAS, **I want** the auth surface (CSRF, cookie flags, Secure on HTTPS-vs-HTTP, exempt routes) to be documented as a single coherent threat model, **so that** future changes to session / cookie / CSRF code have a stated baseline to compare against and the four-deferral history is closed.

**Acceptance Criteria:**
- New file `docs/auth-threat-model.md` covering: deployment shape (single-tenant LAN/NAS, anonymous reads, authenticated writes), trust boundaries, attacker models (drive-by browser, LAN-local, post-compromise lateral), what mybibli *does* defend against (CSRF token, SameSite=Lax, HttpOnly, session rotation on login, last-active-admin guard, scanner-guard), what it *does not* (TLS termination handled by reverse proxy, no client cert auth, no per-user authorization scope — see CLAUDE.md § single-tenant)
- `MYBIBLI_COOKIE_SECURE` flag semantics documented: required for prod-HTTPS deployments, off-by-default for LAN HTTP dev; the threat model explains why "off + LAN-only HTTP" is an accepted posture
- The four sub-items of #17 each cross-referenced and either marked "implemented in story 8-2" or "accepted-posture, see § X" with the section cited
- Audit-friendly: `src/templates_audit.rs::csrf_exempt_routes_frozen` is referenced from the doc as the test that enforces the frozen exempt-route allowlist; same for `forms_include_csrf_token`
- Linked from `README.md` § Security and from `CLAUDE.md` § Architecture
- Unit tests: none (docs-only)
- E2E: none

#### Story 10.2: CSRF rejection UX + mobile logout (closes #45)
**As a** logged-in librarian or admin, **I want** a CSRF token drift on a plain-form submission to surface a visible "session expired, please reload" page instead of a silent redirect to `/`, **and** I want a working logout button in the mobile nav, **and** the keepalive fetch fallback to handle a 403 by re-showing the warning.

**Acceptance Criteria:**
- Plain-form CSRF rejection for an *authenticated* session emits a full-chrome HTML response (status 403) with localized banner "Session expired — please reload to continue" (new i18n keys `csrf_session_drifted_title` / `csrf_session_drifted_message`); the existing `csrf_rejected_*` keys remain for the HTMX-envelope path
- `templates/components/nav_bar.html` mobile menu gets a parallel `<form method="POST" action="/logout">` with the `_csrf_token` hidden input, inside the `{% if role != "anonymous" %}` branch, styled full-width per mobile menu convention
- `static/js/session-timeout.js`'s `fetch("/session/keepalive", ...)` callback inspects the response status; on 403, re-show the warning toast with a "Reload page" CTA
- The fix preserves issue #185's regression test (sub-location form CSRF token still asserted)
- Unit tests: the new `build_rejection_response` branch (authenticated + form + non-HTMX) returns 403 with the full HTML page, not 303
- E2E: simulate token drift via DB tweak → submit a plain form → assert 403 page renders with the i18n banner; mobile viewport → click logout → assert redirected to `/login`
- CSP: zero inline JS introduced; the keepalive change stays in `static/js/session-timeout.js`

#### Story 10.3: Mobile DataTable card mode (closes #159)
**As a** librarian on a mobile device, **I want** `/loans`, `/borrowers` and `/title/:id` to render the row data as stacked cards on narrow viewports (< md breakpoint), **so that** I do not have to horizontally scroll a table to read a row.

**Acceptance Criteria:**
- A new template fragment (`templates/components/data_table_mobile_card.html` or equivalent) renders one card per row with field labels stacked above values; consumed by `/loans`, `/borrowers`, and the volumes list on `/title/:id`
- Tailwind breakpoint switch: `hidden md:table-row` / `md:hidden` (or `flex md:hidden`) so the desktop table and the mobile card list are mutually exclusive — no duplication in the rendered HTML, no JS toggle
- Card layout: title row (primary identifier — loan ID / borrower name / volume V-code), then 2-column grid of remaining fields, then actions row (Return / Edit / Delete)
- CSP: class-driven only, no inline `style="..."`
- All three pages keep their existing role-gating, pagination, and filtering intact — the change is purely the renderer
- Existing axe-core spec for these three pages passes (no new contrast or semantic regressions)
- Unit tests: rendered HTML for each page contains both the table (with `md:table-row` classes) and the card list (with `md:hidden` classes); both carry the same data
- E2E (mobile viewport via Playwright `viewport: { width: 375, height: 667 }`):
  - `/loans` → cards visible, table hidden, all loan info accessible without horizontal scroll
  - `/borrowers` → same shape
  - `/title/:id` volumes table → same shape

#### Story 10.4: Admin tabs → select dropdown on mobile (closes #160)
**As an** admin on a mobile device, **I want** the `/admin` tab strip to render as a `<select>` dropdown on narrow viewports (< md breakpoint), **so that** the tabs stay on a single visual row regardless of viewport.

**Acceptance Criteria:**
- `templates/components/admin_tabs.html` renders both the existing `flex flex-wrap` tab strip (with `hidden md:flex`) and a new `<select>` with `md:hidden` containing one `<option>` per tab; the `<select>`'s `name=tab` triggers HTMX swap on `change` (`hx-get="/admin"`, `hx-trigger="change"`, `hx-push-url="true"`)
- Selected tab is reflected in both surfaces — `aria-selected="true"` on the desktop button and `selected` on the dropdown option
- Keyboard a11y: dropdown is fully keyboard-navigable; desktop tab strip retains its existing keyboard semantics
- CSP: no inline JS; the change is via `hx-*` attributes already used elsewhere
- The `forms_include_csrf_token` audit's allowlist is NOT touched (the dropdown is a GET, not a POST)
- Unit tests: rendered HTML contains both surfaces with correct selected-state flags
- E2E (mobile viewport): navigate to `/admin?tab=health` → dropdown shows "Health" selected → change to "Users" → URL becomes `/admin?tab=users` → users panel renders; desktop viewport → tab strip visible, dropdown hidden

#### Story 10.5: a11y full coverage — entity-detail routes (closes #162)
**As a** maintainer, **I want** the axe-core full-coverage spec to also cover `/title/:id`, `/borrower/:id`, `/contributor/:id`, `/series/:id`, and `/setup`, **so that** the WCAG 2.2 AA gate truly covers every reachable surface.

**Acceptance Criteria:**
- `tests/e2e/specs/accessibility-full.spec.ts` extended with the five excluded routes
- Each entity-detail route uses a Playwright fixture that seeds the minimum data needed (title, borrower, contributor, series) before navigation; reuse `tests/e2e/helpers/isbn.ts::specIsbn` for ISBN-derived test data
- `/setup` test reuses the pattern from `setup_wizard_step_admin_renders_help_icon` (seed an empty users + sessions state, navigate, assert axe-clean)
- Any new violation surfaced by the extended coverage is either fixed in this story (preferred) or filed as a GitHub issue with `severity:low` and linked from the spec's `test.skip()` block (acceptable for non-trivial a11y debt)
- CI's `e2e` job continues to run the full spec without flakes (parallel-safe data isolation via `specIsbn`)
- Foundation Rule #7 — the spec is a smoke test layer, NOT counted toward an epic smoke test (this epic's smoke is the 10.3 mobile flow)
- Unit tests: none (test infrastructure)
- E2E: the new tests themselves

### Epic 11: An AI assistant proposes, the librarian decides

A local AI agent — Claude Code first, then Hermes Agent or any other MCP client — explores the catalog through a built-in MCP server and proposes series, title attachments, metadata and covers that the provider chain could not find. The agent never writes to the catalog: every change is a proposal that a Librarian or Admin accepts, edits or rejects on a dedicated page. A series' missing tomes become first-class "expected tomes", settled automatically when scanned and one click away from the wishlist. The epic opens with four production fixes.

**FRs:** FR122–FR147
**NFRs:** NFR42–NFR48 (plus NFR3 CSP and NFR12 a11y unchanged)
**ARs:** AR27–AR31
**UX-DRs:** UX-DR31–UX-DR34 (UX-DR8 Modal reused)
**Issues:** #493 (MCP server), #494, #495, #496, #497

**Scope note — a deliberate bundle.** Epic 10 retro action A5 ("no more Epic N+1"; production bundles become `polish-N` specs) is reversed for this epic by decision of the project lead on 2026-10-27. The four fixes (#497, #495, #494, #496) are unrelated to the MCP server; they ride this epic so that releases follow epics rather than a burst of small patches.

**Releases — one exception.** An intermediate patch release **v1.20.1** is cut after stories 11.1–11.3 (ISBN-10 and Library of Congress hurt daily cataloging). Everything else ships in the release that closes the epic, after its retrospective.

**Key decisions (party-mode session, 2026-10-27).**
- Endpoint `/api/mcp` (inherits the `/api/*` CSRF short-circuit; the frozen exempt-route allowlist is unchanged) — #493 says `/mcp`, the epic is authoritative.
- SDK: the official `rmcp` crate pinned to `=3.8.0`, confined to `src/mcp/` (AR27). No upgrade during the epic except for a security advisory surfaced by the daily advisory scan (#481); story 11.22 decides on any upgrade before the release. Measurements feed the SDK re-examination of another project that chose a hand-written transport (AR31).
- No client is privileged: standard streamable HTTP, both protocol revisions, explicit `Origin` / `Host` validation, MCP Inspector (NFR42, NFR43).
- Access to the proposals page: navigation entry with a pending-count badge plus a dashboard indicator; the navigation bar is not compacted.

**Sequencing.** 11.1 → 11.3 (independent, parallelisable) → **v1.20.1** → 11.4 → 11.5 (`propose` scope) → 11.6 (spike + endpoint; blocks the MCP tool stories) → 11.7 → 11.8 → 11.9 (blocks all proposal stories) → 11.10 → 11.11 → 11.12 → 11.15 → 11.16 → 11.17 → 11.18 → 11.19 → 11.20 → 11.21 → 11.22 (`rmcp` checkpoint) → 11.23 (epic smoke, Foundation Rule #7) → 11.24 → retrospective → release.

**Stories:**


#### Story 11.1: Recognise an ISBN-10 at scan (closes #497)

As a librarian,
I want an ISBN-10 to be scanned like an ISBN-13,
So that older books and comics get their metadata and are not catalogued twice.

**Covers:** FR122

**Acceptance Criteria:**

**Given** a valid ISBN-10 such as `2205001213`
**When** it is scanned on `/catalog`
**Then** it is classified as `isbn`, converted to `9782205001211`, and the title is created and fetched exactly as for the ISBN-13

**Given** an ISBN-10 whose check digit is `X`
**When** it is scanned
**Then** it receives the same treatment

**Given** a 10-digit code whose ISBN-10 checksum fails
**When** it is scanned
**Then** it is not taken for an ISBN and the current classification applies

**Given** a title already catalogued under its ISBN-13
**When** its ISBN-10 is scanned
**Then** the existing title is returned and no duplicate is created

**And** checksum validation and conversion live in one helper in `src/utils.rs` (Foundation Rule #1), used by both `routes/catalog.rs::detect_code_type` and `services/search.rs::detect_code`, so a home-page search by ISBN-10 finds a title stored under its ISBN-13
**And** unit tests cover a valid ISBN-10, an `X` check digit, a bad checksum and the conversion; E2E covers an ISBN-10 scan creating the title with its ISBN-13, and an ISBN-10 scan returning an existing title
**And** `catalog.rs` (3,050 lines, above Rule #12) is not split here — that is separate tech debt

#### Story 11.2: Library of Congress through SRU (closes #495)

As a librarian,
I want the Library of Congress provider to answer again,
So that English-language titles get their authoritative source back.

**Covers:** FR123

**Acceptance Criteria:**

**Given** an ISBN known to the Library of Congress
**When** the provider chain consults the LoC provider
**Then** title, contributors, publisher and date come from the SRU / MARCXML record (`lx2.loc.gov`), and `www.loc.gov/books/?fo=json` is no longer called

**Given** a response carrying `cf-mitigated: challenge` from any LoC endpoint
**When** it is received
**Then** it is logged at `warn` as a Cloudflare challenge, distinct from a plain HTTP error, and the chain moves on to the next provider

**Given** a non-success SRU response
**When** it is received
**Then** it is logged at `warn` (today `debug`)

**And** the User-Agent is built from `CARGO_PKG_VERSION` plus the project URL, replacing the hard-coded `mybibli/1.5.0` and `mybibli/1.14.0`
**And** no attempt is made to pass the challenge
**And** UNIMARC zone completion (CR #439) keeps working, under its existing tests
**And** unit tests use the existing mock base URLs (`LOC_SRU_BASE_URL`) for a nominal MARCXML record, an empty result and a challenge response

#### Story 11.3: Rotate the "Recent additions" triangle (closes #494)

As a visitor,
I want the triangle in front of "Recent additions" to show whether the section is open,
So that I can see its state at a glance.

**Covers:** FR124

**Acceptance Criteria:**

**Given** the section is closed
**When** I open it
**Then** the triangle points down, and points right again when I close it

**Given** an open state restored from `localStorage` on load
**When** the page renders
**Then** the triangle already points down

**And** the change is CSS only (`group` on `<details>`, `group-open:rotate-90` on the icon), CSP-clean, no JavaScript
**And** E2E (`home.spec.ts`) asserts the icon's computed transform when open and when closed

#### Story 11.4: Sticky navigation bar (closes #496)

As a user,
I want the navigation bar to stay visible while I scroll,
So that I never have to scroll back up to reach the menu.

**Covers:** FR125

**Acceptance Criteria:**

**Given** a long page (home, catalog, series detail, admin)
**When** I scroll to the bottom
**Then** the navigation bar stays at the top of the viewport

**Given** the "Skip to content" link
**When** it is activated
**Then** its target is not hidden under the bar (`scroll-padding-top`: 48 px below `md`, 56 px from `md`)

**Given** the mobile menu is open while the bar is stuck
**When** I use it
**Then** it stays usable and above the content

**Given** an open modal or the feedback list
**Then** they still render above the bar

**Given** a printable page (wishlist print)
**When** it is printed
**Then** the bar is not repeated

**And** the navigation is not compacted (CR #443 breakpoints unchanged)
**And** E2E (`responsive-layouts.spec.ts`) asserts the bar is in the viewport after scrolling at mobile, tablet and desktop widths, and that the skip link's target is visible

#### Story 11.5: The `propose` API-key scope

As an admin,
I want to issue an API key that can only read and propose,
So that an AI agent can never modify the catalog directly.

**Covers:** FR126, NFR44

**Acceptance Criteria:**

**Given** Admin → API keys
**When** I create a key
**Then** I can choose the `propose` scope besides `read` and `write`, and the key gets a distinct plaintext prefix (`mybibli_pr_…`)

**Given** a `propose` key
**When** it calls a `/api/v1` read endpoint
**Then** the call succeeds
**And** `PATCH /api/v1/titles/{id}` answers 403 `insufficient_scope`

**Given** a `read` or `write` key
**Then** it never carries the `propose` right (NFR44); a new `ApiKeyPropose` extractor requires exactly the `propose` scope

**And** a migration extends `api_keys.scope` to accept `propose`; existing keys are unchanged
**And** `ApiKeyScope::from_db` maps `propose` explicitly (today any unknown value silently falls back to `Read`)
**And** the scope label and help text exist in all four locale files (`tests/locale_parity.rs`)
**And** unit tests cover the full scope matrix; E2E covers creating a `propose` key from Admin → API keys

#### Story 11.6: MCP endpoint on `/api/mcp` with `rmcp` (spike + foundation)

As a librarian using Claude Code,
I want to connect my AI agent to mybibli,
So that it can start exploring the catalog.

**Covers:** FR127, NFR42, NFR43, NFR45, NFR46, AR27, AR28, AR31

**Acceptance Criteria:**

**Given** the dependency `rmcp = "=3.8.0"`
**Then** it is referenced only from `src/mcp/`; tools implement a mybibli-owned trait and no `rmcp` or JSON-RPC type crosses that interface (AR27, NFR46)

**Given** a request to `/api/mcp` with a `propose` key
**When** the client opens with `initialize` (revision `2025-11-25`) or calls a tool directly without a session (revision `2026-07-28`)
**Then** both succeed (NFR42), and an unknown protocol revision is refused cleanly

**Given** a missing, `read` or `write` key
**Then** the endpoint refuses access

**Given** an `Origin` outside the allowlist or a `Host` outside the configured hosts
**Then** the request is refused (NFR43); the operator can configure the allowed hosts (the NAS is not loopback) — the mechanism is decided in this story and documented

**And** the endpoint exposes one real read tool, `get_title`, going through `services/`
**And** the maximum request body size is set explicitly (NFR45)
**And** the CSRF exemption is inherited through `/api/*`; `csrf_exempt_routes_frozen` stays green (AR28)
**And** Rust integration tests cover both protocol revisions, the scope matrix, and `Origin` / `Host` rejection; the MCP Inspector check and a real Claude Code session are manual steps recorded in the PR with a screenshot
**And** the AR31 measurements (crates added, build-time and binary-size deltas, friction with Axum 0.8 and the middleware stack) are recorded in the story file
**And** if `rmcp` proves unusable, the story records that finding and switches to a hand-written transport behind the same trait — an explicit, documented decision, never a silent swap

#### Story 11.7: Catalog read tools

As an AI agent,
I want to search and read the catalog,
So that I can identify what I could propose.

**Covers:** FR128, AR27

**Acceptance Criteria:**

**Given** a `propose` key
**Then** the tools `search_titles` (text, ISBN, media type, genre; paginated), `get_title` (enriched: volumes, contributors and roles, series and position, cover present or not, manually edited fields) and `search_contributors` return structured JSON

**And** soft-deleted rows never appear, and pagination is capped server-side
**And** every tool is a thin adapter over `services/` (`search.rs`, `title.rs`) — no SQL in `src/mcp/`
**And** every tool carries a description and an input schema clear enough for an agent to use it without external documentation
**And** integration tests cover each tool, plus an unknown and a soft-deleted identifier

#### Story 11.8: Series and gaps read tools

As an AI agent,
I want to see series, their gaps and the incomplete titles,
So that I know what to look for on the web.

**Covers:** FR129

**Acceptance Criteria:**

**Given** a `propose` key
**Then** the tools `list_series`, `get_series` (type, total count, positions, omnibus flags, gaps computed as in `SeriesModel::list_with_gaps`), `list_titles_without_cover` and `list_titles_with_incomplete_metadata` are available

**Given** `list_titles_with_incomplete_metadata`
**Then** a title is incomplete when it lacks a description, a publisher, a contributor or a publication year, and the list can be filtered by missing field

**And** all lists are paginated and exclude soft-deleted rows
**And** `get_series` does not include expected tomes yet — story 11.10 adds them
**And** integration tests cover each tool on seeded data (a series with gaps, a title without a cover, a title without a description)


#### Story 11.9: Proposals schema and service

As a librarian,
I want every agent proposal stored with its sources and the state of what it targets,
So that I can review it safely later.

**Covers:** FR134, FR140, NFR47, AR29

**Acceptance Criteria:**

**Given** the migration
**Then** it creates `proposals` (kind `series_create` / `series_attach` / `metadata` / `cover`; status `pending` / `accepted` / `rejected` / `stale`; filing API key; sources; decided-by user; decided-at; optional rejection reason) and `proposal_items` (one line per action: target table, target id, the target's `version` at filing time, proposed values), both following AR24

**Given** a proposal without sources, or with a source whose scheme is not `http` / `https`
**When** it is filed
**Then** it is refused with an explicit error (FR134, NFR47)

**Given** a pending proposal whose target entity changed version or was deleted
**When** its staleness is checked
**Then** it is marked `stale` (FR140)

**And** the service exposes filing, listing, detail and status transitions; only `pending` → `accepted` / `rejected` / `stale` is allowed, and nothing leaves a final state
**And** the cover staging directory is created and configured next to `covers/`, unused for now
**And** JSON columns are read with `CAST(… AS CHAR)` (MariaDB gotcha) and `cargo sqlx prepare` is run
**And** unit and integration tests cover source validation, the transition rules and staleness detection

#### Story 11.10: Expected tomes — data and auto-settle at scan

As a librarian,
I want a series to know the tomes I do not own,
So that its gaps have names and settle by themselves once I scan them.

**Covers:** FR129 (expected tomes), FR141, FR145, AR29

**Acceptance Criteria:**

**Given** the migration
**Then** `series_expected_tomes` exists (series, position, title, optional ISBN-13, origin `manual` / `proposal`, settled title nullable), following AR24

**Given** a valid ISBN-10 entered for an expected tome
**Then** it is stored as ISBN-13 using the story 11.1 helper

**Given** an unsettled expected tome with an ISBN
**When** a title with that ISBN is catalogued (scan or manual creation)
**Then** the title is attached to the series at that position, the expected tome is marked settled, and the scan feedback says so (FR145)

**Given** that position is already held by another title of the series
**Then** no attachment is made, the expected tome stays unsettled, and the feedback reports the conflict

**And** the MCP tool `get_series` now returns expected tomes (completing story 11.8)
**And** the service offers create, update, delete and list-by-series, used by manual entry (11.11) and by proposals (11.12)
**And** unit and integration tests cover CRUD, auto-settle, the position conflict, and an ISBN-10 stored as ISBN-13

#### Story 11.11: Expected tomes — series page and wishlist

As a librarian,
I want to see and manage a series' missing tomes from its page and send them to the wishlist,
So that I know what to buy.

**Covers:** FR142, FR147, UX-DR34

**Acceptance Criteria:**

**Given** a series detail page
**Then** expected tomes appear in the positions grid with their title, in the missing squares of UX-DR16; everyone who can see the series (anonymous included) sees them, only Librarian and Admin can act on them

**Given** a Librarian
**When** they add, edit or delete an expected tome
**Then** the change is saved (FR147); deletion uses the UX-DR8 Modal, never `hx-confirm`

**Given** an expected tome
**When** I choose "Add to wishlist"
**Then** a wishlist item is created with its title, its ISBN and a note naming the series and the position (FR142, UX-DR34)

**Given** an expected tome whose ISBN is already on the wishlist
**Then** the action says so instead of creating a duplicate

**And** labels exist in all four locale files; the page stays CSP-clean; every form carries the CSRF token
**And** E2E: a Librarian adds an expected tome, sends it to the wishlist, then scans its ISBN — the tome shows as owned at the right position and the wishlist item is linked

#### Story 11.12: Series proposal tools

As an AI agent,
I want to propose a new series, or attachments to an existing one,
So that the librarian can group volumes without searching by hand.

**Covers:** FR130, FR131

**Acceptance Criteria:**

**Given** a `propose` key
**Then** `propose_series_create` (name, type, total count, existing titles with position and omnibus flag, expected tomes with position / title / ISBN, sources) and `propose_series_attach` (target series, titles, expected tomes, sources) are available
**And** each call files one proposal per series (one item per line) and returns its id and status

**Given** an unknown or soft-deleted title, a position ≤ 0, or a position used twice in the proposal
**Then** the proposal is refused with an error an agent can act on

**Given** an active series with the same name
**When** `propose_series_create` is called
**Then** it is refused and the response points to `propose_series_attach` with that series' id

**Given** a pending proposal already targeting the same series
**Then** the new one is refused and the response returns the existing proposal's id

**And** every item records its target's `version` (staleness detection); expected tomes carry the origin `proposal`
**And** integration tests cover the nominal case, each refusal and the duplicate

#### Story 11.13: Metadata proposal tool

As an AI agent,
I want to propose a title's missing information,
So that titles the providers never found become complete.

**Covers:** FR132

**Acceptance Criteria:**

**Given** a `propose` key
**Then** `propose_title_metadata` accepts a title, a subset of its editable fields (subtitle, description, publisher, publication year, Dewey, contributors with role) and sources

**Then** the proposal stores, for each field, the current value next to the proposed one, and drops fields whose value would not change

**Given** a field outside that list, or a value the existing title-edit validation would reject
**Then** the proposal is refused field by field with an explicit message

**And** contributors are proposed by name and role; whether they already exist is settled at acceptance (story 11.18)
**And** integration tests cover a nominal proposal, an unchanged field, an invalid field and a soft-deleted title

#### Story 11.14: Cover proposal tool and staging purge

As an AI agent,
I want to submit a cover I found,
So that the librarian can approve it without downloading it.

**Covers:** FR133, NFR45, NFR48

**Acceptance Criteria:**

**Given** a `propose` key
**Then** `propose_cover` accepts a title, the image (base64), its media type and the source URL

**Then** the image passes the same checks as a manual upload (decode and size bounds of #479) before it is written to the staging directory (NFR45)

**Given** a title that already has a cover
**Then** the proposal is accepted and flagged as a replacement

**Given** an invalid, oversized or unsupported image
**Then** it is refused and nothing is written to the staging directory

**And** the service provides *promote* (staging → `covers/`) and *discard*, called by rejection (story 11.16) and acceptance (story 11.18)
**And** revoking an API key marks its pending proposals stale and purges their staged covers; the scheduled purge (story 8-7) also removes orphaned staged files (NFR48)
**And** integration tests cover a valid image, a refused image, a replacement, key revocation and orphan purging

#### Story 11.15: Proposal history and resubmission delay

As an AI agent, I want to know what was rejected and why; as an admin, I want to set how soon a rejected proposal may come back,
So that the librarian is not asked the same thing over and over.

**Covers:** FR135, FR136, AR30

**Acceptance Criteria:**

**Given** a `propose` key
**Then** `list_my_proposals` returns its own proposals, filterable by status, with the decision date and the optional rejection reason for decided ones (FR135)

**Given** Admin → System
**Then** a "Delay before a rejected proposal can be resubmitted" setting exists, default 90 days, stored in `settings` (AR30, story 8-5 pattern)

**Given** a proposal equivalent to one rejected within the delay
**When** it is filed
**Then** it is refused and the response gives the date from which it will be accepted again (FR136)
**And** two proposals are equivalent when they share the kind and the target: the series (by id, or by normalised name for a creation), the title plus the same set of fields for metadata, the title for a cover

**And** labels exist in all four locale files
**And** tests cover the history, the delay (refused inside it, accepted after it, with a simulated clock) and the setting


#### Story 11.16: Proposals page — list, detail, reject

As a librarian,
I want to see pending proposals and turn down the ones I do not want,
So that the agent's suggestions are reviewed in one place.

**Covers:** FR137, FR138 (reject), FR146 (reject), UX-DR31

**Acceptance Criteria:**

**Given** a Librarian or Admin
**When** they open `/proposals`
**Then** they see the list (kind, target, filing date, key label, status), filterable by status and kind; an anonymous visitor is redirected to login

**Given** a proposal's detail
**Then** its items, proposed values (as escaped text, NFR47) and sources are shown, each source opening in a new tab (`target="_blank" rel="noopener noreferrer"`)

**Given** a pending proposal
**When** I reject it through the UX-DR8 Modal
**Then** I can enter an optional reason; the proposal becomes `rejected`; who decided and when are recorded (FR146); a staged cover is discarded

**And** modals close via `HX-Trigger: modal-close`; no `hx-confirm`; CSP-clean; labels in all four locale files
**And** integration tests cover listing, filtering, rejection with and without a reason, and the discard of a staged cover; E2E: a Librarian logs in from a blank browser, opens a proposal and rejects it with a reason

#### Story 11.17: Accept a series proposal

As a librarian,
I want to accept a series proposal,
So that the series, its attachments and its expected tomes enter the catalog in one step.

**Covers:** FR138 (accept, series), FR140, FR146 (accept)

**Acceptance Criteria:**

**Given** a pending `series_create` or `series_attach` proposal
**When** I accept it through the UX-DR8 Modal
**Then** staleness is re-checked, then all items are applied in one transaction through `services/`: the series is created (or the target series used), titles are attached with their positions and omnibus flags, expected tomes are created with origin `proposal`; who decided and when is recorded (FR146)

**Given** a proposal that has gone stale (a title or the series changed or was deleted since filing)
**When** I accept it
**Then** nothing is applied, the proposal is marked `stale`, and the message explains why in plain words (`docs/error-message-style.md`)

**Given** a failure while applying one item
**Then** the whole transaction rolls back and the proposal stays `pending`

**And** the accept action and its states (pending, stale, accepted) are shown on the detail page built in story 11.16
**And** integration tests cover `series_create`, `series_attach`, staleness and rollback; E2E: a Librarian accepts a series proposal and finds the series with its titles and expected tomes

#### Story 11.18: Accept a metadata or cover proposal

As a librarian,
I want to accept a metadata or cover proposal,
So that a title I could not complete gets the information or cover the agent found.

**Covers:** FR138 (accept, metadata and cover), FR140, FR144, FR146 (accept)

**Acceptance Criteria:**

**Given** a pending `metadata` proposal
**When** I accept it
**Then** staleness is re-checked; the title fields are updated in one transaction; contributors are resolved (an existing contributor with the same name and role is reused, otherwise created); the written fields are marked as manually edited (FR144); who decided and when is recorded

**Given** a pending `cover` proposal
**When** I accept it
**Then** staleness is re-checked; the staged cover is promoted to `covers/` after the decision is committed (replacing the existing cover when flagged as a replacement); who decided and when is recorded

**Given** a stale metadata or cover proposal
**When** I accept it
**Then** nothing is applied, the proposal is marked `stale`, and the message explains why in plain words

**And** a later automatic metadata re-download leaves the accepted fields untouched (#232 protection)
**And** integration tests cover metadata acceptance, contributor reuse and creation, cover promotion and replacement, staleness, and re-download protection; E2E: a Librarian accepts a metadata proposal and a cover proposal and sees both on the title page

#### Story 11.19: Edit a proposal before accepting it

As a librarian,
I want to correct a proposal rather than reject it,
So that I keep the agent's work while fixing its mistakes.

**Covers:** FR139, UX-DR31

**Acceptance Criteria:**

**Given** a pending proposal
**Then** before accepting I can edit the series name, type and total count, each title's position and omnibus flag, the proposed values and the expected tomes, and I can remove any item (FR139)

**Then** edits pass the same validation as filing, and the agent's original values are kept next to the edited ones so the history shows what changed

**Given** two people editing the same proposal at once
**Then** optimistic locking on the proposal refuses the second save with the project's usual conflict message

**Given** a proposal whose items were all removed
**Then** it can only be rejected, not accepted

**And** inline editing reuses `static/js/inline-form.js`; CSP-clean
**And** unit tests cover validation and locking; E2E edits a position, removes an item, accepts, and checks the series

#### Story 11.20: Side-by-side view for metadata and covers

As a librarian,
I want to compare what exists with what is proposed,
So that I can decide at a glance.

**Covers:** FR137, NFR47, UX-DR31

**Acceptance Criteria:**

**Given** a metadata proposal
**Then** each field shows its current and proposed values side by side, and changed fields are highlighted by more than colour alone (WCAG)

**Given** a cover proposal
**Then** the current cover (or the placeholder) and the proposed image are shown side by side, and a replacement is flagged

**And** the staged image is never public: it is served by an authenticated route (`/proposals/{id}/cover`, Librarian and Admin), not under `/covers/`
**And** proposed values are rendered as escaped text, never as HTML (NFR47)
**And** unit tests cover the staged-image route (anonymous redirected, Librarian 200); axe passes on both views; E2E covers both views

#### Story 11.21: Access to the proposals page

As a librarian,
I want to see at once that proposals are waiting,
So that they do not pile up.

**Covers:** FR143, UX-DR32, UX-DR33

**Acceptance Criteria:**

**Given** a Librarian or Admin
**Then** a "Proposals" entry appears in the navigation bar with a pending-count badge; the badge disappears at zero and its `aria-label` states the count; anonymous visitors see neither

**Given** the home dashboard
**Then** a "Pending proposals" indicator follows the existing indicator pattern and links to `/proposals` (UX-DR33)

**Given** a decision taken on `/proposals`
**Then** the badge is up to date on the next navigation

**And** the navigation bar is not compacted; if `responsive-layouts.spec.ts` shows an overflow at `lg` with an Admin's full link set, the story stops and reports to the project lead instead of deciding alone (UX-DR32)
**And** labels exist in all four locale files
**And** E2E: the badge and the indicator appear with a pending proposal and disappear once it is decided

#### Story 11.22: `rmcp` checkpoint before the release

As a maintainer,
I want to decide deliberately whether to upgrade `rmcp`,
So that the release ships neither a needless change nor a known flaw.

**Covers:** NFR46, AR31

**Acceptance Criteria:**

**Given** the pinned `=3.8.0`
**When** the checkpoint runs
**Then** the versions published since then and their release notes are listed in the story file

**Then** the decision is explicit: upgrade only for an open security advisory, a protocol revision a targeted client requires, or a fix we need — otherwise stay on 3.8.0 and record why

**Given** an upgrade
**Then** it touches only `src/mcp/`, the full suite passes again, and the MCP Inspector check and the Claude Code session are redone

**And** the AR31 measurements are completed (final dependency weight; upgrade cost in files and time, if any) in an "rmcp cost record" section of the story file, feeding the retrospective

#### Story 11.23: Epic 11 smoke test (Foundation Rule #7)

As a maintainer,
I want one test that walks the epic's core journey from a blank browser,
So that I know the pieces work together.

**Covers:** Foundation Rule #7 (FR126–FR147 end to end)

**Acceptance Criteria:**

**Given** a blank browser with no injected cookie
**When** the test runs
**Then** it chains: admin login through `loginAs` → creation of a `propose` key in Admin → API keys → a scripted MCP client (`tests/e2e/helpers/mcp.ts`, plain JSON-RPC over `fetch`) searches two titles and files a series proposal with two titles and one expected tome → the badge shows 1 → open the proposal, change a position, accept → the series page shows both titles at the right positions and the expected tome → send the expected tome to the wishlist → scan its ISBN → it shows as owned

**And** data is isolated (`specIsbn`, unique names); no `waitForTimeout`
**And** the test is green under `CI=true npx playwright test --workers=2` (Foundation Rule #13), since it touches shared state
**And** if this test fails, the epic is not done

#### Story 11.24: Documentation

As an operator,
I want to know how to connect an agent and how to handle proposals,
So that I can use the feature without reading the code.

**Covers:** FR126–FR147 (documentation), AR31

**Acceptance Criteria:**

**Given** the user manual (English and French)
**Then** a new chapter covers creating a `propose` key, configuring the allowed hosts, connecting Claude Code (`claude mcp add --transport http …` with the authorization header), the proposals page (accept, edit, reject with a reason), and expected tomes with the wishlist
**And** the connection page stays generic (address, header, scope) so it applies to Hermes Agent or any other MCP client

**And** the PDFs are rebuilt
**And** `CLAUDE.md` documents the new patterns: the `src/mcp/` layer, the proposal lifecycle, expected tomes, cover staging and its purge
**And** `docs/auth-threat-model.md` covers the new surface: the `propose` scope, `/api/mcp`, `Origin` / `Host` validation, agent content treated as untrusted
**And** release documentation (Foundation Rule #19) is done at release time, not in this story

### Epic 12: Proposals, after a first real use

The first production agent session (2026-10-30: 352 proposals filed, 245 accepted, 190 titles improved) showed where the proposal workflow rubs: a cover accepted on a title made every other pending proposal for that title stale (55 of about 300 decisions), the agent spent its first effort on the very providers mybibli had just exhausted, and the proposals list led the librarian to the title page instead of the proposal. The same day, an agent asked to check the spelling of every title could not propose a single correction: the main title is not a proposable field. The epic smooths those four points and adds a small scan fix (#502).

**FRs:** FR148–FR152 (FR149 refines FR140, FR152 extends FR132)
**NFRs:** none new (NFR3 CSP, NFR12 a11y, NFR42–NFR48 unchanged)
**UX-DRs:** UX-DR35
**Issues:** #502, #542, #560, #561, #563 (and #535 items 1–2, reviewed in Story 12.2)

**Release.** v1.22.0 at the close of the epic, after its retrospective. It also carries the #558 fix (truncated JPEG covers refused), merged on `main` on 2026-10-30; the v1.21.1 documentation already on `main` is rewritten into the v1.22.0 sweep (Foundation Rule #19).

**Key decisions (project lead, 2026-10-30).**
- #542: staleness per field — a hand edit to a touched field still makes the proposal stale; nothing is ever overwritten.
- #560: static option — no migration; per-title lookup attempts stay a possible follow-up. Providers that found nothing are a lower priority for the agent, never an exclusion.
- Next: Epic 13 is the sidebar (#547), unless a bug needs fixing first; the base path (#492) comes later.

**Sequencing.** 12.1 → 12.2 → 12.3 → 12.4 → 12.5 (independent, any order; 12.2 first among the proposal stories as the largest, 12.5 after it so a title correction is judged per field) → 12.6 (epic smoke, Foundation Rule #7) → 12.7 → retrospective → release v1.22.0.

**Stories:**

#### Story 12.1: ISBN with hyphens or spaces (closes #502)

As a librarian,
I want an ISBN typed as printed on the book to be recognised,
So that typing `978-2-205-00121-1` finds or creates the same title as scanning it.

**Covers:** FR148

**Acceptance Criteria:**

**Given** an ISBN-13 or ISBN-10 typed with hyphens or single spaces (`978-2-205-00121-1`, `2-205-00121-3`, `2 205 00121 3`)
**When** it is entered on `/catalog`
**Then** it is classified `isbn`, normalised to the ISBN-13 digits, and handled exactly as the bare code (existing title returned, or title created and fetched)

**Given** the same input in the home search
**When** it is searched
**Then** the title stored under the ISBN-13 is found

**Given** a code that is not an ISBN once the separators are removed (bad checksum, wrong length, other characters)
**When** it is entered
**Then** the current classification applies unchanged (no new false positive)

**And** separator stripping lives in one helper in `src/utils.rs` used by `routes::catalog::detect_code_type` and `services::search::detect_code` (Foundation Rule #1), next to `isbn10_to_isbn13`
**And** unit tests cover hyphens, spaces, ISBN-10 with `X`, mixed separators and the negative cases; E2E covers a typed hyphenated ISBN on `/catalog` and in the home search

#### Story 12.2: Per-field staleness (closes #542)

As a librarian,
I want accepting a cover not to make the same title's metadata proposal stale, and the reverse,
So that I can review an agent's proposals in any order without having them filed again.

**Covers:** FR149

**Acceptance Criteria:**

**Given** a pending metadata proposal and a pending cover proposal on the same title
**When** the cover proposal is accepted, then the metadata proposal
**Then** both apply; the second is not stale

**Given** two pending metadata proposals on the same title touching disjoint fields
**When** both are accepted in turn
**Then** both apply

**Given** a pending metadata proposal for `description`
**When** the description is edited by hand (or by another accepted proposal) before it is accepted
**Then** accepting it applies nothing and marks it stale, with the current reason copy

**Given** a pending metadata proposal adding contributors
**When** a contributor it proposes was credited in the same role meanwhile
**Then** the existing contributor rule applies (already-credited ones are skipped) and the proposal is not stale for that reason alone

**Given** a pending cover proposal
**When** the title's cover changed since filing (accepted proposal, upload, fetch)
**Then** accepting it is refused as stale

**And** the comparison uses the values recorded per item at filing (`current`), re-read under the existing lock order (proposal → items → targets) in `services/acceptance.rs::check_staleness_in`; series proposals keep their version and live-state checks (#521)
**And** a title deleted since filing still makes any proposal on it stale
**And** #535 items 1–2 (metadata field-set equivalence, title-wide cover rejection) are brought to the project lead at story validation, since per-field staleness touches the same notion of "the same proposal"; whatever is decided is either done here or left in #535
**And** unit tests cover the per-kind comparison; DB integration tests cover the five scenarios above under concurrency-safe locking; E2E covers accepting a cover then a metadata proposal on the same title, both applied
**And** `CLAUDE.md` (proposal lifecycle) and the manual's *Outdated proposals* section are updated

#### Story 12.3: Tell the agent where mybibli already searched (closes #560)

As a librarian working with an agent,
I want the agent to know which sources mybibli already queried,
So that it looks elsewhere first instead of repeating the same lookups.

**Covers:** FR150

**Acceptance Criteria:**

**Given** an MCP client
**When** it initialises
**Then** the server instructions name, per media type, the metadata and cover providers mybibli queries, built from the provider registry (not a hand-maintained list), in English

**Given** `list_titles_with_incomplete_metadata` and `list_titles_without_cover`
**When** the agent reads their descriptions
**Then** they say that the listed titles went through that provider chain without a usable result at their last lookup, that other sources should come first, and that those providers may hold the record now

**And** keyed providers without a key (OMDb, TMDb, Google Books) are named only when configured, read at request time like the rest of `AppSettings`
**And** the registry test of `src/mcp/tools/mod.rs` stays green (closed schemas, read tools `read_only`); the text is checked by a unit test (providers present, "may" wording, no exclusion wording)
**And** E2E (`mcp-read-tools.spec.ts`) asserts the `initialize` instructions name the book providers

#### Story 12.4: A readable proposals list (closes #561)

As a librarian,
I want each row of the proposals list to take me to the proposal and show what it proposes,
So that I review quickly and never land on the title page by mistake.

**Covers:** FR151, UX-DR35

**Acceptance Criteria:**

**Given** the proposals list
**When** it renders
**Then** each row has one primary link into `/proposals/{id}` and the catalog link is secondary and labelled (e.g. "View title"), with no nested interactive elements

**Given** a metadata proposal row
**Then** it lists the proposed fields (localized labels)

**Given** a pending cover proposal row
**Then** it shows a small thumbnail of the proposed image (librarian-only, through `GET /proposals/{id}/cover`), lazily loaded, with alt text

**And** the mobile card mode shows the same information; axe-core passes on `/proposals`; CSP stays strict (no inline style or script)
**And** the UX choice (whole-row link vs primary subject link, proposal number column or not) is made at story creation with a quick mock-up, then recorded in #561
**And** templates audit, unit tests for the row view model, and E2E (click the row → detail page; thumbnail present for a cover proposal) cover it
**And** the manual's *The list* section is updated (EN + FR)

#### Story 12.5: The title can be proposed (closes #563)

As a librarian working with an agent,
I want the agent to be able to propose a correction of a title's main title,
So that spelling mistakes, and records that only carry their ISBN as a title, can be fixed through the review workflow.

**Covers:** FR152

**Acceptance Criteria:**

**Given** `propose_title_metadata`
**When** the agent passes `title` among the fields
**Then** a metadata proposal is filed with a `title` line showing the current and the proposed value, under the same rules as the other fields (sources required, unchanged value dropped, closed schema)

**Given** a proposed title that is empty or blank, or longer than the `titles.title` column
**When** it is filed
**Then** it is refused field by field with an explicit message — a proposal never empties a field

**Given** a pending proposal correcting the title
**When** it is accepted
**Then** the title is written, added to `manually_edited_fields` (a later automatic re-fetch never overwrites it), and the title page, search and lists show the new title

**Given** a pending proposal correcting the title
**When** the title was edited by hand meanwhile
**Then** accepting it is refused as stale (per-field rule of Story 12.2)

**And** the librarian can edit the proposed title before accepting it (Story 11.19 rules), and remove the line like any metadata line
**And** the tool description lists `title` and says a correction must cite its source; the registry test stays green; `title` is added to the equivalence key's field set (Story 11.15) so a rejected title correction blocks an equivalent one for the delay
**And** unit tests (validation, item shape), DB integration tests (file, accept, stale, edit) and E2E (an agent proposes a corrected title, the librarian accepts it, the title page shows it) cover it

#### Story 12.6: Epic 12 smoke test (Foundation Rule #7)

As the project,
I want one end-to-end journey from a blank browser through the epic's core flow,
So that the epic is proven done.

**Covers:** Foundation Rule #7 (FR148–FR152 end to end)

**Acceptance Criteria:**

**Given** a blank browser with no injected cookie
**When** the test runs
**Then** it chains: admin login through `loginAs` → a hyphenated ISBN typed on `/catalog` creates the title → a `propose` key is created → a scripted MCP client reads the instructions (book providers named), files a metadata proposal correcting the title and adding a description, and a cover proposal, on that title → on the proposals list, the cover row shows its thumbnail and the metadata row its fields → open the cover proposal from the row and accept it → open the metadata proposal and accept it → both are applied (the corrected title shows on the title page), neither is stale

**And** data is isolated (`specIsbn`, unique names); no `waitForTimeout`
**And** the test is green under `CI=true npx playwright test --workers=2` (Foundation Rule #13)
**And** if this test fails, the epic is not done

#### Story 12.7: Documentation

As an operator,
I want the manual to describe the new behaviour,
So that the proposal workflow is documented as it now works.

**Covers:** FR148–FR152 (documentation)

**Acceptance Criteria:**

**Given** the user manual (English and French)
**Then** chapter 13 describes per-field staleness, what the agent is told about providers, title corrections, and the new list; the scan chapter mentions typed ISBNs with separators
**And** the PDFs are rebuilt
**And** `CLAUDE.md` reflects the new staleness rule in the proposal-lifecycle pattern
**And** release documentation (Foundation Rule #19, v1.22.0, replacing the v1.21.1 wording already on `main`) is done at release time, not in this story

### Epic 13: Cataloguing for real

The first mass entry session (2026-10-31 → 2026-11-02: about 260 volumes scanned in three afternoons) and the agent session that enriched the comics the next day (371 proposals filed) showed where cataloguing rubs. The scanner reads a label twice and the second read shows an error; a label scanned again shows "already assigned" even under its own title; a volume attached to the wrong title (publisher EANs shared by several albums) can never be moved; eight titles stayed without metadata only because Google Books was saturated at the time of the scan; titles entered before v1.21.0 with an ISBN-10 never resolve; descriptions show raw HTML; the tome number sits inside the title text; nothing tells what was entered last Saturday — not even the agent; and the agent cannot attach an owned title at a position the series already expects. The epic fixes those points, lets anyone mark a doubtful record, and gives the volume lists their full location.

**FRs:** FR153–FR160
**NFRs:** none new (NFR3 CSP, NFR12 a11y, NFR42–NFR48 unchanged)
**UX-DRs:** UX-DR36, UX-DR37
**Issues:** #574, #576, #577, #578, #579, #580, #581, #582, #583, #584, #585, #586, #588; #554 item 1

**Release.** v1.23.0 at the close of the epic, after its retrospective.

**Key decisions (project lead, 2026-11-03).**
- #574: an identical code received again within a short window is ignored (decided 2026-11-01).
- #579: the tome number stays on `title_series.position_number` (omnibus titles hold several positions; a title may belong to several series), but behaves as the title's number: shown as "Tome N" everywhere, editable from the title page. The "Tome N" text never stays in `titles.title`; a title not yet in any series keeps the stripped number as a non-authoritative hint that pre-fills the position when a series is attached. Titles already catalogued are cleaned through the MCP agent (title correction and series proposals) — no bulk tool.
- #580: a volume on loan can be reassigned; the loan follows the volume.
- #581: an **anomaly** is a notion distinct from the "À contrôler" shelf-audit flag (#237): a reason, on titles and volumes, its own list. The MCP agent can propose an anomaly mark; the librarian decides.
- #586: the date added (and the technical modification date, displayed only) is enough — no "modified by hand" date.
- #588: added to the epic on 2026-11-03 — it blocks about 51 attachments the agent prepared.
- The sidebar (#547) moves to Epic 14; agent purchase price / value (#564) to Epic 15; the other agent requests (#587, #589, #590, #591) to a later epic.

**Sequencing.** 13.14 (found while planning: it reddens CI) → 13.1 → 13.2 → 13.3 → 13.4 → 13.5 (fixes, independent) → 13.6 → 13.7 → 13.8 → 13.9 → 13.10 → 13.11 (13.11 after 13.10: both touch series positions) → 13.12 (epic smoke, Foundation Rule #7) → 13.13 → retrospective → release v1.23.0.

**Stories:**

#### Story 13.1: Scan duplicates and an existing label (closes #574, #585)

As a librarian scanning a pile of books,
I want a double read of the scanner to be ignored, and a label I scan again to tell me where it is,
So that I am never shown an error for something I did right.

**Covers:** bug fixes

**Acceptance Criteria:**

**Given** a code submitted on `/catalog`
**When** the same code is submitted again in the same session within the duplicate window (≈ 1 s, a named constant locked by a unit test)
**Then** the second submission is ignored — no second action, a discreet note at most — and a deliberate rescan after the window is processed normally

**Given** a V-code that already labels a volume of the title in context, and no active location
**When** it is scanned
**Then** the scan answers "already recorded for this title" as an info feedback, not an error

**Given** a V-code that labels a volume of **another** title
**When** it is scanned with a title in context
**Then** the feedback names the title it belongs to (its title text, or its ISBN when no metadata arrived yet), links to the volume, and says the volume can be moved to another title (Story 13.8)

**And** a user-input refusal of a scan is logged at INFO or WARN, never ERROR
**And** unit tests cover the window and the three V-code cases; E2E covers a double read (one action) and the re-scan of a pair already recorded (info, not error)

#### Story 13.2: A throttled metadata fetch is retried (closes #583)

As a librarian,
I want a title whose lookup failed only because a provider was saturated to be looked up again later,
So that it does not stay without metadata for a transient reason.

**Covers:** bug fix

**Acceptance Criteria:**

**Given** a metadata fetch whose chain returned nothing **and** met at least one 429/503
**When** it ends
**Then** the title is left in a "to retry" state (not the final "no result" state), and a background task retries it later with bounded attempts and a growing delay

**Given** a chain that returned nothing without any throttling
**Then** the current final "no result" state is kept

**Given** a retry that finds metadata
**Then** the title is updated exactly as at scan (`manually_edited_fields` respected) and the pending-updates delivery is unaffected

**And** the retry task follows the existing background-task patterns (`src/tasks/`, `MissedTickBehavior::Skip`), stops after its last attempt, and logs each outcome
**And** unit tests cover the state decision and the back-off schedule; a DB integration test covers a throttled title picked up and resolved by the task; the eight production titles of #583 are re-fetched after deployment

#### Story 13.3: ISBN-10 titles stored as UPC are converted (closes #584)

As a librarian,
I want titles catalogued before v1.21.0 with an ISBN-10 to carry their ISBN,
So that metadata providers can find them.

**Covers:** bug fix (data)

**Acceptance Criteria:**

**Given** a live title whose code is UPC-typed and passes the ISBN-10 checksum
**When** the conversion runs (migration or one-shot startup step)
**Then** it becomes an ISBN title carrying the ISBN-13, and its metadata is fetched again

**Given** the ISBN-13 already belongs to another live title
**Then** the title is left unchanged and the collision is logged (no merge)

**Given** a UPC code failing the ISBN-10 checksum (e.g. `2205025062`), or any other UPC code
**Then** it is left unchanged

**And** the conversion uses `utils::isbn10_to_isbn13` (Foundation Rule #1) and is idempotent
**And** DB integration tests cover conversion, collision and the negative cases

#### Story 13.4: Descriptions as plain text (closes #578)

As a reader of a title page,
I want the description to read as text,
So that I never see `<p>`, `<b>` or `&lt;` in it.

**Covers:** bug fix

**Acceptance Criteria:**

**Given** a provider description carrying HTML tags or entities (Google Books, Comic Vine)
**When** it is stored
**Then** tags are removed (paragraph and line breaks kept as line breaks), entities decoded once, whitespace normalised — by one helper in `src/utils.rs` used by every provider

**Given** descriptions already stored with tags or entities
**When** the one-shot cleanup runs
**Then** they are converted the same way, except fields in `manually_edited_fields`

**Given** a description with line breaks
**Then** the title page shows its paragraphs, still escaped (no `|safe`, CSP unchanged)

**And** unit tests cover tags, nested tags, entities (named, numeric, double-encoded), and plain text left untouched; a DB integration test covers the cleanup

#### Story 13.5: Every series in the selector, Recent additions in table mode (closes #576, #577)

As a librarian,
I want to choose any series from a title page, and see Recent additions in the mode I chose,
So that the 26th series is reachable and the home page is consistent.

**Covers:** bug fixes

**Acceptance Criteria:**

**Given** more than 25 live series
**When** a librarian opens the series selector on a title page
**Then** every live series is offered (a dedicated unpaginated `id, name` query; a searchable control if the plain list is unwieldy)

**Given** the browse mode set to table
**When** the Recent additions section is shown
**Then** it renders as a table with the browse table's columns, and switches live with the toggle like `#browse-results`

**And** unit tests and E2E cover both (26+ series created in the spec; mode toggle on the home page)

#### Story 13.6: The full location of a volume in every list (closes #582)

As a librarian looking for a volume,
I want its location shown as a full path,
So that "Shelf 3" is never ambiguous.

**Covers:** FR160

**Acceptance Criteria:**

**Given** a list of volumes with their location (title page table and cards, and every other volume listing found at story creation)
**When** it renders
**Then** each location shows its full path (e.g. "House › Living room › Bookcase › Shelf 3") built by the existing path builder of the volume page (Foundation Rule #1), with the L-code kept

**And** a long path stays readable on narrow screens (wraps, or abbreviated with the full path accessible); axe-core passes
**And** the path is computed without one query per volume
**And** unit tests and E2E cover a volume on a nested location

#### Story 13.7: Date added — pages, search and the agent (closes #586)

As a librarian (and as the agent working for her),
I want to know when titles and volumes were added,
So that I can review what was entered since a given day.

**Covers:** FR153

**Acceptance Criteria:**

**Given** a title page or a volume page
**Then** it shows "Added on" and "Modified on" (localized dates)

**Given** the search and browse pages
**When** the librarian sorts by date added, or filters "added since <date>"
**Then** titles are sorted / filtered by their creation date, and a title also counts as added when one of its volumes was added in the period

**Given** the "Recently catalogued" dashboard indicator
**Then** it counts titles created in the window **or** that received a volume in the window

**Given** the MCP tools
**Then** `get_title` and `search_titles` return `created_at` / `updated_at` (and each volume of `get_title` its `created_at`), and `search_titles` accepts an `added_since` date filter with the same "title or one of its volumes" rule; the registry test, `tests/common/mcp.rs` and `MCP_TOOLS` stay in sync

**And** dates are returned as ISO 8601 UTC to the agent and localized in the web UI
**And** unit tests, DB integration tests and E2E (web filter; MCP `added_since`) cover it

#### Story 13.8: Move a volume to another title (closes #580)

As a librarian,
I want to move a volume to the title it really belongs to,
So that a label attached under the wrong title can be fixed without losing the volume.

**Covers:** FR154, UX-DR36

**Acceptance Criteria:**

**Given** a volume page, as a librarian
**When** the librarian chooses "Move to another title", searches and picks the target title, and confirms in the UX-DR8 modal
**Then** the volume's title changes under optimistic locking; its label, location, condition, values, loans (an active loan included) and history stay with it

**Given** the target is the current title, or a deleted title
**Then** the move is refused with an explicit message

**And** the move is recorded in the logs (volume, from, to, who)
**And** CSRF, role check and the modal scanner-guard invariant apply; axe-core passes
**And** unit tests, DB integration tests (move, concurrent edit, loan follows) and E2E (move a volume, both title pages updated) cover it

#### Story 13.9: Mark a doubtful record — by hand or proposed by the agent (closes #581)

As a librarian,
I want to mark a title or a volume as an anomaly with a reason, and let the agent propose such marks,
So that strange barcodes and doubtful records can be found and fixed later.

**Covers:** FR155, FR156, UX-DR37

**Acceptance Criteria:**

**Given** a title or volume page, as a librarian
**When** the librarian marks it as an anomaly with a reason (required, bounded)
**Then** the page shows the mark and its reason; the mark is cleared by hand only

**Given** the anomalies list (reachable from the navigation or the dashboard, librarian+)
**Then** it lists marked titles and volumes with their reason and date, links to each, and can be filtered by kind

**Given** the MCP agent
**When** it calls the new `propose_anomaly_mark` tool with a title or volume and a reason (and sources)
**Then** a proposal is filed (it does not change the catalog); accepting it marks the target, rejecting it does not; a target already marked or deleted makes it stale

**Given** `get_title`
**Then** it tells whether the title and each of its volumes is marked, so the agent does not propose twice

**And** the anomaly is distinct from the "À contrôler" flag (#237), which is unchanged
**And** the tool follows the epic 11 proposal rules (registry, `PROPOSE_TOOLS`, closed schema, "does not change the catalog" and "`sources`" in the description, `Refusal` mapping, lock scope from the target index)
**And** unit tests, DB integration tests (file, accept, reject, stale) and E2E (mark by hand; agent proposal accepted) cover it

#### Story 13.10: The tome number (closes #579)

As a librarian,
I want the tome number shown and edited as the title's own, and never left inside the title text,
So that series read cleanly and titles sort correctly.

**Covers:** FR157, FR158

**Acceptance Criteria:**

**Given** metadata whose title starts or ends with a tome marker (`Tome 12`, `T12`, `T. 12`, `Vol. 12`, `n° 12`, …)
**When** it is stored
**Then** the marker is removed from `titles.title`; the number goes to the series position when the title is in exactly one series without a position conflict, otherwise into the title's non-authoritative tome hint

**Given** a title with a tome hint
**When** a series is attached to it
**Then** the position is pre-filled with the hint, and the hint is cleared once attached

**Given** a title in a series
**Then** its page, the lists and the search results show "Tome N" (the position; several for an omnibus), and the librarian can edit the position from the title page

**And** `manually_edited_fields` is respected (a hand-typed title is never rewritten)
**And** the marker parser is one pure function with unit tests over real provider titles (positive and negative: "Les 4 As", "1984", "Spirou et Fantasio 12" are left alone unless a marker is present)
**And** DB integration tests and E2E (a scanned title with a marker; attach with pre-filled position; edit from the title page) cover it

#### Story 13.11: An owned title fills an expected tome by proposal (closes #588)

As a librarian working with an agent,
I want the agent to propose attaching an owned title at a position the series already expects,
So that declaring expected tomes does not lock the series against its owned titles.

**Covers:** FR159

**Acceptance Criteria:**

**Given** a series expecting a tome at position N
**When** the agent files a `propose_series_attach` line for an owned title at N
**Then** the line is accepted at filing when the expected tome has no ISBN or the same ISBN as the title; refused with an explicit message when both ISBNs are known and differ

**Given** such a proposal
**When** it is accepted
**Then** the title is attached at N and the expected tome is settled by it (epic 11 settlement semantics), in the acceptance transaction

**And** staleness and lock order follow the series rules (series → tomes; target index for proposal rows)
**And** unit tests, DB integration tests (accept settles; ISBN mismatch refused; position taken meanwhile → stale) and E2E (agent proposal accepted, the tome shows as owned) cover it

#### Story 13.12: Epic 13 smoke test (Foundation Rule #7)

As the project,
I want one end-to-end journey from a blank browser through the epic's core flow,
So that the epic is proven done.

**Covers:** Foundation Rule #7

**Acceptance Criteria:**

**Given** a blank browser with no injected cookie
**When** the test runs
**Then** it chains: librarian login through `loginAs` → scan an ISBN whose provider title carries a tome marker, then its label twice in a row (one volume, no error) → the title shows without the marker → filter "added since today" finds it → move a volume to another title → mark the title as an anomaly and find it in the anomalies list → the title page shows the full location path of a shelved volume

**And** data is isolated (`specIsbn`, unique names); no `waitForTimeout`
**And** the test is green under `CI=true npx playwright test --workers=2` (Foundation Rule #13)
**And** if this test fails, the epic is not done

#### Story 13.13: Documentation

As an operator,
I want the manual to describe the new behaviour,
So that cataloguing is documented as it now works.

**Covers:** FR153–FR160 (documentation)

**Acceptance Criteria:**

**Given** the user manual (English and French)
**Then** it describes double reads and label re-scans, moving a volume, anomalies (by hand and by the agent), the date added, the tome number, and full location paths; the agent chapter documents the new tool and fields
**And** the PDFs are rebuilt
**And** `CLAUDE.md` reflects new patterns (anomaly proposals, tome hint)
**And** release documentation (Foundation Rule #19, v1.23.0) is done at release time, not in this story

#### Story 13.14: Concurrent key revocations no longer deadlock (#554, item 1)

As an administrator,
I want revoking an API key always to succeed,
So that a revocation never answers "Server error" — and the CI suite stops failing on it.

**Covers:** bug fix (found while planning the epic: CI run 41604087139, `1213 (40001): Deadlock found` on `POST /admin/api-keys/{id}/revoke` while another key was revoked 1 ms apart)

**Acceptance Criteria:**

**Given** two keys revoked at the same time, each with pending proposals
**When** both revocations run
**Then** both succeed; each marks only its own key's pending proposals stale

**And** `ProposalModel::lock_pending_of_key` starts from the key index (`FORCE INDEX (idx_proposals_api_key)`), never from the status range — the epic 12 retro A1 lock-scope rule — and the revocation transaction is retried on deadlock (40001) only, like acceptance
**And** a lock-scope regression test (`a_revocation_does_not_lock_proposals_of_another_key`, two connections) proves one revocation does not wait on the other key's proposals
**And** #554 item 1 is closed by this story (item 2 stays open)


### Epic 14: The sidebar

The top navigation bar no longer scales: an admin's full link set overflowed `lg` in French and German before the Proposals entry was added, the stopgap of story 11-21 moved the bar/menu switch to `xl` with about 16 px to spare in French, and the next entry will overflow again. The epic replaces the bar with a collapsible left sidebar on wide screens and a drawer on small ones, so label length per locale stops mattering and the wide tables (catalog, loans, proposals, admin) get their width back.

**FRs:** none new (navigation shell)
**NFRs:** none new (NFR3 CSP, NFR12 a11y unchanged)
**UX-DRs:** UX-DR38, UX-DR39 (UX-DR32's `xl` stopgap superseded)
**Issues:** #547

**Release.** v1.24.0 at the close of the epic, after its retrospective.

**Key decisions (project lead, 2026-11-04, on the interactive mock-up `_bmad-output/planning-artifacts/ux-sidebar-mockup.html`).**
- Layout as in the mock-up: expanded 224 px / collapsed 64 px from `lg` (1024 px); drawer below `lg`, tablets included (no third, "always collapsed" behaviour).
- The collapsed / expanded state is remembered **per browser** (`localStorage`, wrapped in try/catch; no migration) and **starts expanded**.
- A **Home** entry heads the list (new locale key in the four files); the logo still links home.
- Language, theme, logout and the collapse toggle sit at the foot of the sidebar; the Proposals badge stays a number in both states (pill on the icon when collapsed).
- Icons: Heroicons v2 outline (MIT), self-hosted as inline SVG in an Askama include — no icon font, no CDN, CSP unchanged.

**Sequencing.** 14.1 (wide screens) → 14.2 (drawer; removes the old panel) → 14.3 (epic smoke, Foundation Rule #7) → 14.4 → retrospective → release v1.24.0.

**Stories:**

#### Story 14.1: Sidebar on wide screens (UX-DR38)

As a librarian working on a computer,
I want the navigation in a left sidebar I can collapse,
So that every entry fits whatever the language and the wide tables get their width back.

**Covers:** UX-DR38

**Acceptance Criteria:**

**Given** any page at a width ≥ 1024 px, for each role (anonymous, librarian, admin)
**Then** a full-height left sidebar shows the entries of that role in the mock-up's groups and order, each with its icon and label, the current page marked with `aria-current="page"` (never by colour alone); the Proposals entry keeps its badge and its `aria-label` with the exact count; anonymous visitors see Log in at the foot instead of Log out
**And** the foot carries the language select, the theme toggle, Log out and a collapse toggle (`aria-expanded`, `aria-controls`); collapsed, the bar is 64 px wide, entries show icons only, each keeps its accessible name, and a tooltip appears on hover and on keyboard focus; the badge becomes a pill on the icon
**And** the state is remembered in `localStorage` (try/catch: a blocked storage just means "expanded"), starts expanded, and is applied before first paint by an external script loaded in `<head>` (CSP: no inline script, no inline style) — no flash of the wrong width
**And** the sidebar stays in view while the page scrolls (its own scroll if taller than the viewport); modals, toasts and the connection-lost overlay stay above it (`templates_audit::fixed_surfaces_stack_above_sticky_nav` updated); print hides it
**And** the top bar is gone at ≥ 1024 px; below 1024 px the current bar and panel keep working (their switch moves from `xl` to `lg`) until Story 14.2 replaces them
**And** on `/catalog`, toggling the sidebar never moves focus out of the scan field's flow nor drops a feedback entry; the scanner-guard invariant is unchanged
**And** one navigation template is the single source of the entries (no second hand-copied list); a new Home entry uses a new `nav.home` key in the four locales (`locale_parity`)
**And** no entry overflows at 1024, 1280 and 1440 px in fr, en, de and it with an admin's full link set (Playwright measurement); axe passes in both states, light and dark
**And** unit tests (template rendering per role, audit tests) and E2E (collapse / expand, persistence across a reload, tooltip on focus, badge in both states, every entry reachable by keyboard) cover it; the specs that target the old bar at ≥ `lg` are adapted

#### Story 14.2: Navigation drawer on small screens (UX-DR39)

As a librarian on a phone or a tablet,
I want the same navigation in a drawer,
So that the screen stays for the content and every entry is one tap away.

**Covers:** UX-DR39

**Acceptance Criteria:**

**Given** any page at a width < 1024 px
**Then** a slim top bar shows the menu button (`aria-expanded`, `aria-controls`) and the logo; the menu button opens the sidebar's navigation as a drawer from the left over a scrim, always expanded (no collapse toggle), with a close button
**And** Escape, a tap on the scrim, the close button or following a link close it; focus moves into the drawer on open and back to the menu button on close; the page behind is inert while it is open
**And** while the drawer is open, a scanner burst does not reach `#scan-field` (scanner-guard treats it as a modal surface) and the drawer stacks below modals and toasts
**And** the old mobile panel, its duplicate language form and the `xl` stopgap are removed; the language select, theme toggle and Log in / Log out live in the drawer's foot
**And** no horizontal overflow at 360, 390, 768 and 1023 px in the four locales for every role; `responsive-layouts.spec.ts` and `navbar-hamburger.spec.ts` are rewritten around the new layout; axe passes with the drawer open and closed
**And** unit tests and E2E (open / close by each means, focus return, scanner burst while open, navigation from the drawer) cover it

#### Story 14.3: Epic 14 smoke test (Foundation Rule #7)

As the project,
I want one end-to-end journey from a blank browser through the new navigation,
So that the epic is proven done.

**Covers:** Foundation Rule #7

**Acceptance Criteria:**

**Given** a blank browser with no injected cookie
**When** the test runs
**Then** it chains, at 1280 px: login through `loginAs` → navigate from the sidebar to Catalog, Loans and Proposals (badge visible) → collapse the sidebar → reload: still collapsed → navigate by an icon → expand; then at 390 px: open the drawer → navigate → the drawer is closed on the new page → log out from the drawer

**And** no `waitForTimeout`; green under `CI=true npx playwright test --workers=2` (Foundation Rule #13)
**And** if this test fails, the epic is not done

#### Story 14.4: Documentation

As an operator,
I want the manual to describe the new navigation,
So that it matches what users see.

**Covers:** UX-DR38, UX-DR39 (documentation)

**Acceptance Criteria:**

**Given** the user manual (English and French)
**Then** the chapters that describe the menu bar describe the sidebar (expanded, collapsed, remembered per browser) and the drawer; screenshots that show the old bar are replaced
**And** the PDFs are rebuilt
**And** `CLAUDE.md` describes the navigation shell (single navigation template, state script, stacking rule) and drops the `xl` stopgap notes
**And** release documentation (Foundation Rule #19, v1.24.0) is done at release time, not in this story

### Epic 15: The agent's next tasks

After epics 13 and 14, the agent sessions keep asking for the same things: tell it once how this library works instead of pasting instructions every session, let it correct a series it knows is finished, and let it help estimate what the collection is worth. The epic also fixes the day boundaries, which are cut in UTC.

**FRs:** FR161–FR166
**NFRs:** none new (NFR3 CSP, NFR12 a11y, NFR42–NFR48 unchanged; an agent never writes the catalog, NFR44)
**UX-DRs:** UX-DR40, UX-DR41
**Issues:** #602, #614, #590, #564

**Release.** v1.25.0 at the close of the epic, after its retrospective.

**Key decisions (project lead, 2026-11-04).**
- #614 (MCP skills): both access paths — MCP prompts the librarian triggers from the client, and consultation by the agent itself (`initialize` instructions list name + description, read-only `get_skill`); Admin-only editing through a web tab; no version history (current text, date and author of the last change); the agent cannot propose skills.
- #590 (series modification): a total lower than an owned position or a live expected tome is **refused and explained** (at filing; stale at acceptance if the catalogue changed meanwhile), naming the positions in the way; the agent first proposes removing the surplus expected tomes. Series kinds keep `version`-based staleness.
- #564 (value): purpose is the value of the **collection** as a whole. First version = current value proposals (amount in the default currency, sources, date) + the list price as a labelled stand-in when the purchase price is missing + coverage on the value statistics. Valuation history, low/high ranges, complete-series premium and a "collection" grouping are later candidates.
- #602 (time zone): an Admin → System setting, default `Europe/Zurich` (`chrono-tz`), effective without restart.

**Sequencing.** 15.1 (time zone, independent) → 15.2 → 15.3 (skills) → 15.4 (series modification) → 15.5 → 15.6 (value) → 15.7 (epic smoke, Foundation Rule #7) → 15.8 → retrospective → release v1.25.0.

**Stories:**

#### Story 15.1: Instance time zone (closes #602)

As a librarian in Switzerland,
I want dates shown and days cut in my local time,
So that a book entered at half past midnight is dated that day.

**Covers:** FR161

**Acceptance Criteria:**

**Given** the setting Admin → System → time zone (IANA name, validated, default `Europe/Zurich`, settings K/V row whitelisted in `admin_system::fetch_setting_rows`, cache reload without restart)
**Then** every date and time shown in the web interface (title / volume added and modified, browse "Added" column, loans and due dates, overdue, wish list, proposals, admin audit and health, …) is rendered in that zone, and web date inputs (`added_since`, …) are converted to UTC bounds of the local day
**And** storage, the HTTP API and the MCP server stay UTC ISO 8601 (MCP date inputs accept an offset)
**And** overdue / day-count computations use the local day consistently; `Local::now()` (wish list) is replaced
**And** unit tests (conversion around midnight and DST changes), DB integration and E2E (an entry seen on the right local day; setting change applies at once) cover it

#### Story 15.2: MCP skills — admin tab (#614, part 1)

As an administrator,
I want to write the instructions my agent should follow, once, in mybibli,
So that I stop pasting them into every session.

**Covers:** FR162, UX-DR40

**Acceptance Criteria:**

**Given** a new table `mcp_skills` (name unique slug `[a-z0-9-]{1,64}`, description ≤ 200 chars, body Markdown ≤ 64 KiB, active flag, `version`, `created_at`, `updated_at`, `deleted_at`, last editor) and an Admin → Skills tab (`/admin?tab=skills`, story 8-1 pattern)
**Then** an Admin can list, create, edit (optimistic locking), deactivate / reactivate and delete (soft delete, Trash restore) skills; Librarians and anonymous visitors cannot reach the tab
**And** the body is shown as text (escaped) — no unescaped HTML rendering; a preview, if any, is sanitised
**And** errors follow `docs/error-message-style.md`; i18n in four locales
**And** unit, DB integration and E2E tests (CRUD, role gating, conflict, trash restore, axe) cover it

#### Story 15.3: MCP skills — served to the agent (#614, part 2)

As a librarian working with an agent,
I want the agent to know the library's skills and me to trigger one from my client,
So that the agent follows the house conventions.

**Covers:** FR163

**Acceptance Criteria:**

**Given** active skills
**Then** the MCP server declares the `prompts` capability: `prompts/list` returns name + description, `prompts/get` returns the body as a user message (unknown or inactive → error); rmcp stays confined to `src/mcp/transport.rs`
**And** the `initialize` instructions (`src/mcp/instructions.rs`) list the active skills (name + description only, bounded size) and point to `get_skill`
**And** a read-only tool `get_skill(name)` (closed schema, `read_only`) returns the body; inactive or deleted → NotFound; registry, `tests/common/mcp.rs` and `MCP_TOOLS` in `tests/e2e/helpers/mcp.ts` updated
**And** the threat model (§ 5.8–5.10) records that skills are admin-trusted content read by a propose-scoped agent and grant nothing beyond its scope
**And** unit, integration (prompts list/get, tool, instructions) and E2E (an MCP client lists and fetches a skill created in the Admin tab) cover it

#### Story 15.4: Series modification proposals (closes #590)

As a librarian,
I want the agent to propose corrections to a series it knows,
So that finished series are closed at the right total without me checking each one.

**Covers:** FR164, UX-DR41 (series part)

**Acceptance Criteria:**

**Given** a new proposal kind (e.g. `series_update`) targeting an existing series, with lines for name, type (open / closed), total and expected-tome removals, filed through a `propose_series_update` tool (propose-tool rules: `sources`, "does not change the catalog")
**Then** filing refuses an unknown series, no change, a duplicate pending proposal (target index), an equivalent rejection, and a total lower than an owned position or a live expected tome not removed by the same proposal — the refusal names the positions
**And** acceptance locks series → tomes, is stale on a `version` change, re-checks the total rule against the live catalogue (stale with the reason), then applies the changes in one transaction; accepted fields count as hand-set
**And** the review screen shows current vs proposed name / type / total and the expected tomes removed; lines are editable / removable like other kinds
**And** lock-scope rule (epic 12 retro A1) with a regression test; unit, DB integration and E2E (agent proposal accepted, series closed at the new total) cover it

#### Story 15.5: Volume value proposals (#564, part 1)

As a librarian estimating my collection,
I want the agent to propose what my volumes are worth, with its sources,
So that the estimate covers the collection without typing each value.

**Covers:** FR165, UX-DR41 (value part)

**Acceptance Criteria:**

**Given** a read path for the agent (a title's volumes with condition, edition comment, purchase price, current value and its date — via `get_title` or a dedicated read tool) and a tool `propose_volume_value` targeting a **volume** (`proposal_items.target_table = 'volumes'`, as in story 13-9)
**Then** an item proposes `current_value` (amount > 0, currency = the default currency; another currency is refused — no FX conversion) and, only when the volume has no purchase price, `purchase_price` as **list price at publication** (the item carries that label)
**And** filing requires `sources`, refuses an unknown volume, a duplicate pending proposal and an equivalent rejection
**And** acceptance is stale per field (the amount changed since filing → stale), writes the amounts and `current_value_updated_at`, marks them hand-set; lock scope from the target index with a regression test
**And** the review screen shows current vs proposed amounts, condition, edition note, sources and the "list price" label
**And** unit, DB integration and E2E cover it

#### Story 15.6: Value coverage (#564, part 2)

As a librarian,
I want to see how much of my collection the value total covers,
So that I know how far to trust it.

**Covers:** FR166

**Acceptance Criteria:**

**Given** the value statistics page (`/stats/value`)
**Then** it shows the number and share of live volumes with a current value, the date range (oldest / newest estimate) and how many estimates are older than one year, overall and per existing breakdown
**And** the agent can find the volumes never valued or valued longest ago (search filter or read tool), so it works through coverage first
**And** unit, DB integration and E2E cover it; axe passes

#### Story 15.7: Epic 15 smoke test (Foundation Rule #7)

As the project,
I want one end-to-end journey from a blank browser through the epic's core flow,
So that the epic is proven done.

**Covers:** Foundation Rule #7

**Acceptance Criteria:**

**Given** a blank browser with no injected cookie
**When** the test runs
**Then** it chains: admin login through `loginAs` → create a skill in Admin → Skills → an MCP client lists it as a prompt and reads it with `get_skill` → the agent files a series modification and a volume value proposal → the librarian accepts both → the series shows the new total and the value statistics show the coverage

**And** no `waitForTimeout`; green under `CI=true npx playwright test --workers=2`; if this test fails, the epic is not done

#### Story 15.8: Documentation

As an operator,
I want the manual to describe the new features,
So that they are documented as they work.

**Covers:** FR161–FR166 (documentation)

**Acceptance Criteria:**

**Given** the user manual (English and French)
**Then** it describes the time zone setting, the Skills tab and how an agent uses skills, series modification and value proposals, and value coverage; the agent chapter lists the new tools and prompts
**And** the PDFs are rebuilt; `CLAUDE.md` and the threat model reflect the new patterns
**And** release documentation (Foundation Rule #19, v1.25.0) is done at release time, not in this story

### Epic 16: What real use showed

The first real session on v1.25.0 and a reading of its production logs showed what to do next: the amounts the librarian accepts are not visible on the volume page, purchase prices are almost all empty, covers cannot reach the server without the agent copying base64 by hand, a mistyped code quietly becomes a title that never resolves, and the nightly NAS backup raises false errors. The two largest route files must be split first, since they block the volume page.

**FRs:** FR167–FR171
**NFRs:** none new (NFR3 CSP, NFR12 a11y, NFR42–NFR48 unchanged; an agent never writes the catalog, NFR44)
**UX-DRs:** UX-DR42
**Issues:** #597, #630 (item 7), #639, #587, #638, #637

**Release.** v1.26.0 at the close of the epic, after its retrospective.

**Key decisions (project lead, 2026-11-06).**
- #639: a volume has **two amounts only**, "Prix d'achat" and "Valeur actuelle estimée", both labels unchanged. No replacement value, no second skill, no per-series lot estimate (a series is the sum of its volumes). The list price may keep filling an empty purchase price: that amount is an estimate in any case. The agent can propose a purchase price alone, and can propose replacing one that is inconsistent (zero or negligible, scale error, clear gap with an attested list price); a librarian decides.
- #638: **warn and let the librarian confirm**, never refuse and never rewrite. Stored codes stay untouched (Rule #20).
- Out of this epic: #591 (duplicate merge), #589, #492.

**Sequencing.** 16.1 (split, no behaviour change) → 16.2 → 16.3 → 16.4 → 16.5 → 16.6 → 16.7 (epic smoke, Foundation Rule #7) → 16.8 → retrospective → release v1.26.0.

**Stories:**

#### Story 16.1: Split the catalog and titles routes (closes #597)

As a maintainer,
I want `routes/catalog.rs` and `routes/titles.rs` under 2 000 lines,
So that the next changes land in focused files (Foundation Rule #12).

**Covers:** Foundation Rule #12

**Acceptance Criteria:**

**Given** `src/routes/catalog.rs` (≈ 3 200 lines) and `src/routes/titles.rs` (≈ 2 800 lines)
**Then** each is under 2 000 lines, tests included, by moving whole concerns into new modules under `src/routes/`
**And** no route, template, SQL query, response or log message changes: the moves carry code as it is, and the `.sqlx` cache is unchanged
**And** the full Rust suite stays green; no new test is needed beyond those that moved

#### Story 16.2: Amounts on the volume page (#630, item 7)

As a librarian,
I want to see what a volume cost and what it is worth on its page,
So that I can check an accepted value without opening the edit form.

**Covers:** FR167

**Acceptance Criteria:**

**Given** the volume page
**Then** it shows the purchase price and the estimated current value with its date, in the instance time zone, using the existing labels; an amount not set reads as such
**And** decimal formatting matches `/stats/value`; the amounts stay visible to the same roles as the volume's edit form, and hidden otherwise
**And** unit and E2E cover it, with axe

#### Story 16.3: Purchase price proposals (closes #639)

As a librarian whose purchase prices are mostly empty,
I want the agent to propose them, even without a value estimate, and to flag those that look wrong,
So that the amounts fill up while I keep the decision.

**Covers:** FR168

**Acceptance Criteria:**

**Given** `propose_volume_value`
**Then** `current_value` becomes optional, at least one of `current_value` and `list_price` being required
**And** `list_price` is accepted on a volume with no purchase price, and on one with a purchase price only when it matches a listed inconsistent shape (Rule #20; the bounds are set in the story file); any other case is refused and explained, nothing being filed
**And** the review shows the old and new amounts, why the existing one is inconsistent, and the sources
**And** acceptance goes stale if the purchase price changed since filing, and writes in the same transaction as the other lines; the lock-scope rule (Rule #22) holds
**And** unit, DB integration and E2E (Rule #23) cover it

#### Story 16.4: Cover upload outside the JSON-RPC call (closes #587)

As an agent proposing covers,
I want to send the image as a file,
So that no image is damaged by being copied character by character.

**Covers:** FR169

**Acceptance Criteria:**

**Given** a `propose` key
**When** the agent posts an image in multipart to an authenticated `/api/v1` route
**Then** the image passes the existing checks (size, declared type = magic bytes, limits), is re-encoded and staged, and the response gives an upload token with the SHA-256 and dimensions of the received image
**And** `propose_cover` accepts this token as an alternative to the base64 image, exactly one of the two being required; a token is single-use and bound to its key
**And** unused uploads are removed by the existing staging purge; the per-key limits hold; the server still never fetches a URL given by an agent (threat model § 5.9, updated)
**And** unit, DB integration and E2E cover it, including another key's token, an expired token and a damaged image

#### Story 16.5: Warn on an irregular scanned code (closes #638)

As a librarian,
I want to be warned when a scanned or typed code looks wrong,
So that a lost `X` or a typing error does not quietly become a title that never resolves.

**Covers:** FR170, UX-DR42

**Acceptance Criteria:**

**Given** an all-digit code classified as `upc` that is not an EAN-8, UPC-A or EAN-13 with a valid check digit
**Then** the existing media-type choice carries a warning naming what is wrong (length or check digit), and nothing is created until the librarian chooses; the copy follows Rule #9
**And** a valid barcode behaves as before, with no warning
**And** nothing stored is rewritten and the code is kept as entered when confirmed
**And** unit and E2E cover it, with a case where the librarian confirms and one where they correct the code; focus follows Rule #21

#### Story 16.6: Metadata retry log level during backups (closes #637)

As an operator,
I want an expected nightly database outage not to read as an error,
So that an `ERROR` line means "look at this".

**Covers:** FR171

**Acceptance Criteria:**

**Given** a metadata retry tick that fails on a pool timeout
**Then** it is logged at `WARN`; every other failure stays at `ERROR`; the retry behaviour does not change
**And** a unit test covers the choice of level

#### Story 16.7: Epic 16 smoke test (Foundation Rule #7)

As the project,
I want one end-to-end journey from a blank browser through the epic's core flow,
So that the epic is proven done.

**Covers:** Foundation Rule #7

**Acceptance Criteria:**

**Given** a blank browser with no injected cookie
**When** the test runs
**Then** it chains: `loginAs` → scan an irregular code, see the warning, confirm → an agent uploads a cover and proposes it by token, and proposes a purchase price alone → the librarian accepts both → the title shows the cover and the volume page shows the amount
**And** no `waitForTimeout`; green under `CI=true npx playwright test --workers=2`; if this test fails, the epic is not done

#### Story 16.8: Documentation

As an operator,
I want the manual to describe the new behaviour,
So that it is documented as it works.

**Covers:** FR167–FR170 (documentation)

**Acceptance Criteria:**

**Given** the user manual (English and French)
**Then** it describes the amounts on the volume page, purchase price proposals, the cover upload and the scan warning; the agent chapter is up to date
**And** the PDFs are rebuilt; `CLAUDE.md` and the threat model reflect the new patterns
**And** release documentation (Foundation Rule #19, v1.26.0) is done at release time, not in this story

### Epic 17: Everyday entry

The first comics sessions on v1.26.0 left usage notes on entering volumes and titles: a volume could not be added to a title created by hand, adding a volume from the title page means going back through `/catalog` and the ISBN, an ISBN typed by hand is stored as typed and later missed by a scan, a typed code gets none of the scan's warnings, the titles the agent names by id cannot be found, and the comic-tidying skills written for #654 should ship with mybibli as models.

**FRs:** FR172–FR177
**NFRs:** none new (NFR3 CSP, NFR12 a11y, NFR42–NFR48 unchanged; an agent never writes the catalog, NFR44)
**UX-DRs:** UX-DR43, UX-DR44
**Issues:** #651, #652, #565, #643 (items 1 and 2), #653, #656

**Release.** v1.27.0 at the close of the epic, after its retrospective.

**Key decisions (project lead, 2026-11-09).**
- #651 and #652 are the core of the epic; #565, #643 (items 1–2) and #653 join them because they touch the same entry paths.
- #656: default skills are inserted **inactive**. They are both ready-to-use skills and models for the admin's own. Four small independent skills rather than one (`comics-covers`, `comics-series-create`, `comics-series-attach`, `comics-title-spelling`); their texts are attached to #654. Whether a later release may update a default text is decided in the story.
- Out of this epic: the comics shelving plan (#655, own epic), #643 item 3, the series issues (#519, #526, #627, #628), #591, #589, #492.

**Sequencing.** 17.1 → 17.2 (reuses the V-code path fixed in 17.1) → 17.3 → 17.4 → 17.5 → 17.6 → 17.7 (epic smoke, Foundation Rule #7) → 17.8 → retrospective → release v1.27.0.

**Stories:**

#### Story 17.1: A V-code is recognised whatever its case (closes #651)

As a librarian adding a volume,
I want the V-code I type or scan to be recognised,
So that a volume is never refused with a message about media types.

**Covers:** FR172

**Acceptance Criteria:**

**Given** the reported case (a title created by hand, then a V-code entered on `/catalog`, answered with `feedback.code_unsupported`)
**Then** the story first reproduces it and records the exact input in the story file
**And** a code matching `[vV]` followed by exactly 4 ASCII digits is the V-code `V` + those digits on every scan path (`/catalog/scan`, home scan, the title page of 17.2); nothing else is rewritten (Rule #20)
**And** a code that starts with `v`/`V` but has another shape is refused with a message naming the expected shape (Rule #9), not `code_unsupported`; whether `V` + 4 non-digits stays a V-code is checked against the stored labels before tightening
**And** unit tests cover the shapes; an E2E journey creates a title by hand and adds a volume to it with a lowercase V-code

#### Story 17.2: Add a volume from the title page (closes #652)

As a librarian on a title's page,
I want to add a volume by its V-code there,
So that I do not have to go back to `/catalog` and scan the ISBN again.

**Covers:** FR173, UX-DR43

**Acceptance Criteria:**

**Given** `/title/{id}` and a Librarian or Admin
**Then** the volumes section offers a V-code field, with or without existing volumes, that creates a volume on **this** title
**And** it shares the V-code arm of the catalog scan (same validation, same messages: label taken, existing label with a link to `/volume/{id}`, the CR #300 confirmation when the title already has volumes); no second copy of that logic (DRY)
**And** on success the volumes table updates without a reload and focus stays in the field (Rule #21); the scanner guard behaves as on `/catalog`; the field is CSP-clean
**And** the empty-state link to `/catalog` is kept; ISBN entry on `/catalog` is unchanged
**And** unit and E2E cover it (scanner burst, an existing label, an Anonymous visitor who sees no field), with axe

#### Story 17.3: One ISBN rule for every form (closes #565)

As a librarian typing an ISBN by hand,
I want it stored the way a scan stores it,
So that a later scan finds the title instead of creating a duplicate.

**Covers:** FR174

**Acceptance Criteria:**

**Given** manual title creation, the title edit form, the wish list "By ISBN", the scan and the search
**Then** they all go through one shared function: separators removed, an `ISBN` / `ISBN-10` / `ISBN-13` prefix removed (an `ISBN-13 ` prefix before an ISBN-10 starting with `13` keeps all its digits), ISBN-10 converted to ISBN-13, checksum checked; an invalid ISBN is refused with a terse field hint (Rule #9)
**And** the SQL copy of the separator rule in `models/expected_tome.rs` is removed or shown to be unnecessary
**And** titles already stored with separators are repaired once per database (`data_repairs::run_once`), on positive shapes only (Rule #20), without bumping `titles.version`; the repair is first run over the production export and its changes read before review
**And** two stored titles that would collide after the repair are left untouched and logged
**And** unit, DB integration and E2E cover it (a hyphenated ISBN typed by hand, then scanned bare, finds the same title)

#### Story 17.4: Typed codes warned like scanned ones (#643, items 1 and 2)

As a librarian typing a barcode by hand,
I want the same warnings as when I scan it,
So that a mistyped code is caught wherever I enter it.

**Covers:** FR175

**Acceptance Criteria:**

**Given** the UPC field of the manual title form and of the title edit form
**Then** a code that `code_irregularity` flags shows the same warning as a scan, and the librarian confirms or corrects it; a confirmed code is kept as entered, never rewritten
**And** a 12-digit code with a wrong check digit picked from the media-type choice (no preference) is refused with the #384 message, not `error.title.creation_failed` (Rule #9)
**And** unit and E2E cover both paths; #643 item 3 stays open

#### Story 17.5: Find a title by its id (closes #653)

As a librarian following up what the agent reports ("990 is a duplicate of 989"),
I want to reach a title from its number,
So that I can act on it without guessing a URL.

**Covers:** FR176, UX-DR44 (title id)

**Acceptance Criteria:**

**Given** the search field
**Then** a positive id shape (decided in the story, e.g. `#990`) that can never be an ISBN, a UPC or a V-code opens or lists that title, ignoring the filters like an exact ISBN / V-code hit
**And** an id that is unknown answers not found, and an id of a title in the Trash says so; nothing is silently empty
**And** the title page shows the title's id
**And** unit and E2E cover it (Rule #23: on the spec's own titles)

#### Story 17.6: Default MCP skills (closes #656)

As an admin,
I want mybibli to come with a few skills,
So that I can use them as they are or as models for my own.

**Covers:** FR177, UX-DR44 (default skills)

**Acceptance Criteria:**

**Given** the four comic-tidying skills of #654, versioned as files in the repository and embedded in the binary
**Then** at startup each is inserted **inactive**, once per database (`data_repairs::run_once`, one marker per skill), so a skill the admin deletes never comes back
**And** a name already held by a skill, live or in the Trash, is skipped with an `info` log; nothing an admin wrote is overwritten
**And** each default passes `services::mcp_skills` validation (unit test over every embedded file); an inactive default is not served to the agent
**And** Admin → Skills marks a default as "provided by mybibli" rather than "author unknown", in all four locales
**And** the story decides and documents whether a later release may update a default text the admin has not edited
**And** unit, DB integration and E2E cover it (fresh DB, name taken, deleted then restarted)

#### Story 17.7: Epic 17 smoke test (Foundation Rule #7)

As the project,
I want one end-to-end journey from a blank browser through the epic's core flow,
So that the epic is proven done.

**Covers:** Foundation Rule #7

**Acceptance Criteria:**

**Given** a blank browser with no injected cookie
**When** the test runs
**Then** it chains: `loginAs` → create a title by hand with a hyphenated ISBN → on its page, add a volume with a lowercase V-code → scan the bare ISBN on `/catalog` and land on the same title → find the title by its id → see a default skill, inactive, in Admin → Skills
**And** no `waitForTimeout`; green under `CI=true npx playwright test --workers=2`; if this test fails, the epic is not done

#### Story 17.8: Documentation

As an operator,
I want the manual to describe the new behaviour,
So that it is documented as it works.

**Covers:** FR172–FR177 (documentation)

**Acceptance Criteria:**

**Given** the user manual (English and French)
**Then** it describes adding a volume from the title page, the V-code and ISBN entry rules, the typed-code warning, the search by id, and the default skills as models (with their names and purpose); the agent chapter is up to date
**And** the PDFs are rebuilt; `CLAUDE.md` reflects the new patterns
**And** release documentation (Foundation Rule #19, v1.27.0) is done at release time, not in this story

### Epic 18: Maintenance

A review of the dependency versions on 2026-11-11 found no vulnerability but thirteen `cargo audit` warnings (unmaintained, unsound, yanked), semver-compatible updates not taken, a CI still on Node 20, build images that follow `latest`, and the `Audit` workflow red on `main` since 2026-11-09 behind two ignores. This epic takes the safe part of that, plus two small fixes users can see, and adds no feature.

**FRs:** none new
**NFRs:** none new (NFR46 — rmcp pinned exactly — is kept: it is re-pinned on the new version)
**UX-DRs:** none new
**Issues:** #506, #599, #526, #681

**Release.** v1.28.0 at the close of the epic, after its retrospective.

**Key decisions (project lead, 2026-11-11).**
- A small maintenance epic: one or two simple upgrades and one or two fixes, no new feature. It goes before built-in backup, which becomes Epic 19.
- In: semver-compatible updates, pinned build images (#506), the rmcp upgrade (#681), #599, #526.
- Out: the major upgrades (sqlx 0.9, rust-i18n 4, askama 0.16, reqwest 0.13, axum-extra 0.12, tower-http 0.7, rand 0.10, RustCrypto, nix, base64) — their own epic later; htmx 4 — waits until about February 2027; replacing the unmaintained `genpdf` — its own change request; the database engine and version (MariaDB 10.11 on the NAS, a dedicated container, PostgreSQL) — on hold; Renovate — kept aside.
- RUSTSEC-2026-0459 (`libsqlite3-sys` through sqlx's unused SQLite driver) stays ignored until the sqlx upgrade; #681 stays open for that half.

**Sequencing.** 18.1 → 18.2 → 18.3 → 18.4 → 18.5 → 18.6 (epic smoke, Foundation Rule #7) → 18.7 → retrospective → release v1.28.0.

**Stories:**

#### Story 18.1: Semver-compatible updates

As the maintainer,
I want every dependency on its latest compatible version,
So that fixes published upstream reach mybibli without a code change.

**Covers:** maintenance

**Acceptance Criteria:**

**Given** `Cargo.lock`, `package-lock.json` and `tests/e2e/package-lock.json`
**Then** `cargo update` is applied and the remaining `cargo audit` warnings are listed in the story file, each with the crate that pulls it in
**And** Tailwind (4.3.x), Playwright and `@axe-core/playwright` move to their latest compatible versions; `@types/node` follows the Node major used by CI
**And** the vendored Chart.js moves to 4.5.1 (`static/js/vendor/chart.umd.js`); htmx stays on 2.x (latest 2.x patch if one is out)
**And** the CI moves from Node 20 to Node 24; the pinned GitHub Actions are checked against their latest release, each SHA keeping its version comment
**And** the full unit, DB integration and E2E suites are green (`CI=true npx playwright test --workers=2`); a visual check of the dashboard charts and of a page per Tailwind-heavy surface (sidebar, modal) is recorded

#### Story 18.2: Pinned build images (closes #506)

As the maintainer,
I want two builds of the same commit to produce the same image,
So that a dependency moves only when a commit says so.

**Covers:** maintenance

**Acceptance Criteria:**

**Given** the `Dockerfile` and the compose files
**Then** `rust`, `node` and `alpine` are pinned to explicit versions (Rust matching the toolchain used by CI), and the CSS stage installs Tailwind from a committed manifest + lockfile, or at the exact version the repository uses — not `latest`
**And** the Rust toolchain is pinned the same way for local builds and CI (e.g. `rust-toolchain.toml`), or the story records why not
**And** the image builds, starts and passes the E2E suite; the dependency inventory note (where each pinned version lives) is added to `CLAUDE.md` so the next upgrade finds every place

#### Story 18.3: rmcp 3.9 and the audit ignores (#681)

As the maintainer,
I want the MCP server on a fixed rmcp and the Audit workflow green,
So that a real advisory is no longer hidden behind a red badge.

**Covers:** maintenance (NFR46 kept)

**Acceptance Criteria:**

**Given** `rmcp = "=3.8.0"`
**Then** it is re-pinned exactly on the latest 3.x (≥ 3.9.0), still confined to `src/mcp/transport.rs` with the same features; any API change is absorbed there
**And** RUSTSEC-2026-0462 is removed from `.cargo/audit.toml`; RUSTSEC-2026-0459 stays with its reason, and #681 is updated to say it waits for the sqlx upgrade
**And** the MCP unit, integration and E2E suites are green under both protocol versions (`2025-11-25`, `2026-07-28`); the `Audit` workflow is green

#### Story 18.4: The series API returns every series (closes #599)

As a script or tool reading the API,
I want `GET /api/v1/series` to return all the series,
So that nothing past the 25th is silently missing.

**Covers:** fix

**Acceptance Criteria:**

**Given** a library with more than 25 live series
**Then** `GET /api/v1/series` returns all of them — either all at once or through an explicit, documented pagination (`page` + total); the choice is made in the story and documented in the API chapter of the manual
**And** deleted series are never returned
**And** unit and DB integration tests cover more than 25 series; the E2E asserts only on series the spec creates (Rule #23)

#### Story 18.5: Errors visible on the series page (closes #526)

As a librarian on a series page,
I want an error to be shown when an action fails,
So that a click that did nothing is never silent.

**Covers:** fix

**Acceptance Criteria:**

**Given** the series page and an HTMX request from it whose handler fails with an `AppError` (the delete modal of a tome or of the series deleted in another tab, a CSRF rejection)
**Then** the error message is shown on the page (a `#feedback-list` region, as on `/catalog`, or the page's own feedback region) and announced to assistive technologies
**And** focus is not moved by the error (Rule #21)
**And** the other pages answering errors to a missing `#feedback-list` are listed in the story file; each is fixed in this story or gets an issue
**And** an E2E case reproduces the reported case (series deleted in another tab, then "Delete" clicked) and asserts the message

#### Story 18.6: Epic 18 smoke test (Foundation Rule #7)

As the project,
I want one end-to-end journey from a blank browser over what the epic touched,
So that the epic is proven done.

**Covers:** Foundation Rule #7

**Acceptance Criteria:**

**Given** a blank browser with no injected cookie
**When** the test runs
**Then** it chains: `loginAs` → the dashboard with its charts → a series page where an action fails and its message is shown → the series created by the spec read back through `GET /api/v1/series` → an MCP `initialize` answered
**And** no `waitForTimeout`; green under `CI=true npx playwright test --workers=2`; if this test fails, the epic is not done

#### Story 18.7: Documentation

As an operator,
I want the documentation to match what is built,
So that the next upgrade starts from an accurate picture.

**Covers:** maintenance (documentation)

**Acceptance Criteria:**

**Given** the user manual (English and French) and `CLAUDE.md`
**Then** the API chapter describes the series endpoint as fixed in 18.4, and the versions named in the documentation (Tailwind, Chart.js, Node, rmcp) are current
**And** the PDFs are rebuilt
**And** release documentation (Foundation Rule #19, v1.28.0) is done at release time, not in this story

### Epic 19: Fewer bugs, and built-in backup

On 2026-11-09 the production database was erased by a mishandling and restored from the NAS nightly backup, losing a day of entries; mybibli has no backup of its own (#657) and the covers volume no longer matches the database (#658). On 2026-11-18 two production bugs needed a patch (v1.28.1): one had been in the image unseen by every E2E run, the other ran eleven days before anyone read the logs. This epic brings the backup the project lead asked for, and spends its first half on bugs — fixing the ones that matter and changing what lets them through.

**FRs:** FR178–FR182
**NFRs:** NFR49 (NFR3 CSP, NFR12 a11y unchanged)
**UX-DRs:** UX-DR45, UX-DR46
**Issues:** #698, #685, #499, #554, #528, #674, #663 (items 1–3), #541, #519, #689, #538, #679 (items 6–7), #712, #708, #657, #658

**Release.** v1.29.0 at the close of the epic, after its retrospective.

**Key decisions (project lead, 2026-11-18).**
- One user feature: built-in backup and restore (#657) with the cover / database consistency tool (#658). The decisions recorded on #657 (folder never created by mybibli, fixed v1 rotation, restore only of a backup present in the folder, safety backup, checksum, foreign backup kept until restored, usable as the Rule #20 corpus) are the specification.
- "Fewer bugs" means both: fix open ones (part A) and produce fewer — retrospective v1.28.1 actions A1 (E2E checks a control is really seen), A2 (the template audit also covers HTML built in Rust), A4 (Rule #19 checklist) — and catch the ones that reach production sooner (#708).
- #698 is the first story (patch v1.28.1 retrospective, Q2): the location tree's delete is now visible, and a scanner's Enter can confirm its native dialog.
- Practice A3 (patch v1.28.1 retrospective): when a story changes what a user sees on a refusal or an error, the behaviour is settled with the project lead in the story's decisions before the first review pass.
- Error copy promised by earlier retrospectives goes in 19.4: `admin.reference_data.name_taken` and its siblings (epic 18, Q2), `error.isbn.already_used` with a link to the other title (epic 17, Q3; #679 item 7).
- Out: the other deferred Low findings (#630, #632, #661, #665, #667, #669, #672, #679 other items, …), the major dependency upgrades and #681's sqlx half (own epic), the comics shelving plan (#655), duplicate merging (#591), the base path (#492).

**Sequencing.** Part A: 19.1 → 19.2 → 19.3 → 19.4 → 19.5; part B: 19.6 → 19.7 → 19.8 → 19.9; then 19.10 (epic smoke, Foundation Rule #7) → 19.11 → retrospective → release v1.29.0.

**Couplings (Rule #24).** 19.5 and 19.7 both add to the Health tab (`admin_health`, the Health panel template): 19.7 starts from `main` after 19.5's merge. 19.7 and 19.8 need 19.6's backup format and writer. 19.9 and 19.6 both read the covers folder; only 19.9 deletes, and only files of the shape `<digits>.jpg`. 19.2 changes shared E2E helpers: stories after it rebase before their E2E gate.

**Stories:**

#### Story 19.1: Location tree delete through the modal (closes #698)

As a librarian on `/locations`,
I want deleting a location to ask for confirmation in my language, in the application's own dialog,
So that a scanner's Enter cannot delete a location and the labels I hear are mine.

**Covers:** fix (#698), retrospective v1.28.1 A2

**Acceptance Criteria:**

**Given** a location row in the tree
**When** its delete control is used
**Then** confirmation goes through the UX-DR8 modal in `#modal-slot` (like series, borrower and contributor deletion) — no `hx-confirm=` remains — so scanner-guard protects it
**And** the confirm text and the three control labels (add child, edit, delete) go through `t!()` in the four locale files
**And** the audit covers HTML built in Rust: an `hx-confirm=`, a `style="…"` or an inline `on…=` handler in a Rust string literal under `src/` fails `templates_audit` (or a dedicated test), with an allowlist that is empty
**And** an E2E case deletes a location from the tree through the modal, and one checks a scanner burst while the modal is open does not confirm it

#### Story 19.2: A stable E2E suite

As the project,
I want the E2E suite to fail only when something is broken,
So that a red run is believed and a hidden defect is not waved through as "flaky".

**Covers:** fix (#685, #499, #554, #528, #674), retrospective v1.28.1 A1

**Acceptance Criteria:**

**Given** the known intermittent failures #685 (`form-refusals`), #499 (`shelving` undo), #554 (key revocation 500, highest V-code), the series-order dependency #528 and the V-code bands / typing threshold of #674
**Then** each is reproduced (`--repeat-each` under `CI=true --workers=2`) and fixed at its cause — a real application defect found this way is fixed or filed, never retried away
**And** `empty-states`, `dewey-code` and `classification-fieldset` no longer depend on running before the specs that create series (stable ids on the save buttons, assertions on the spec's own scope — Rule #23); the file-name ordering convention is removed
**And** a shared helper asserts a control is really seen (computed `opacity` and `visibility`, not only `toBeVisible`), used by the location tree case and documented in the E2E patterns of `CLAUDE.md`
**And** the CI E2E jobs print the application log (`docker compose logs`) when a test fails
**And** three consecutive full runs under `CI=true --workers=2` on a fresh stack have no flaky test

#### Story 19.3: Simultaneous actions on volumes and contributors

As a librarian,
I want two actions racing each other to leave the catalog consistent,
So that no volume lives on a deleted title and no contributor exists twice.

**Covers:** fix (#663 items 1–3, #541)

**Acceptance Criteria:**

**Given** a volume being added while its title is deleted (#663 item 2)
**Then** the two serialise: the insert transaction share-locks the title row by primary key (Rule #22), so either the volume is added and the delete is refused, or the title is deleted and the add answers "title gone"; a lock-scope regression test is written with the query
**And** the same new V-code posted twice for one title answers the "already recorded" information, not "label taken" (#663 item 1)
**And** on `/catalog`, a title deleted between the context check and the insert clears the context banner and guide strip (#663 item 3)
**And** two concurrent creations of one contributor name leave one contributor (#541), by a unique constraint or a locking read named in the story
**And** DB integration tests reproduce each race (two connections) and fail on the old code

#### Story 19.4: What the user reads

As a librarian,
I want the numbers, errors and focus on screen to be right,
So that I trust what the page tells me.

**Covers:** fix (#519, #689, #538, #679 items 6–7, #712), Rule #9 copy promised by the epic 17 and 18 retrospectives

**Acceptance Criteria:**

**Given** the `/series` list
**Then** its owned / gaps columns use the same rule as the dashboard, the series page and the MCP tools (distinct positions within 1..=total), computed without one query per row (#519)
**And** an error answered to a control low on a long page is visible without moving focus (#689 item 1; e.g. the entry scrolled into view, or a fixed region), and replace-mode OOB updates of `#feedback-list` keep `aria-live` (#689 item 3)
**And** after a successful proposal rejection, focus returns to an element of the list (Rule #21), not `<body>` (#538)
**And** `admin.reference_data.name_taken` and its siblings say what to do (choose another name or reactivate the existing one), `error.isbn.already_used` names and links the title that holds the ISBN and reads correctly on the edit form, and the two title-edit refusals still answered as "Server error (400)" become field refusals (#679 items 6–7) — four locale files, each reviewed against the Rule #9 guide
**And** modal and overlay backdrops dim the page instead of hiding it (#712: `bg-opacity-50` is a Tailwind v3 utility, absent from the v4 build — `bg-black/50`), and the template audit refuses Tailwind v3-only utilities
**And** each fix has a unit or integration test and an E2E case

#### Story 19.5: Production watching at a glance (closes #708)

As the operator,
I want to see from time to time how the instance is doing, without reading the logs,
So that a misbehaving client or a slow database is noticed in days, not weeks.

**Covers:** FR178, UX-DR45 (watching panel)

**Acceptance Criteria:**

**Given** the Admin → Health tab
**Then** a panel shows, since start and over the last 24 hours: slow database statements, connection-pool timeouts, CSRF refusals and API-key refusals, with the three most frequent client addresses of the refusals (`middleware::client_addr`)
**And** the counts are kept in memory (no table, no write per request) and reset on restart, which the panel says
**And** a count above a threshold set in the story shows in a warning colour, with its text (not colour only)
**And** counting adds no database query to a request; unit tests cover the 24-hour window and the top-addresses ordering; an E2E case provokes a CSRF refusal and sees it counted

#### Story 19.6: Writing a backup

As the operator,
I want mybibli to write a complete, checkable backup on request,
So that the library can be recovered — or loaded elsewhere — without restoring all of MariaDB.

**Covers:** FR179 (format and writer), NFR49

**Acceptance Criteria:**

**Given** a `backups/` folder mounted into the container
**When** an Admin asks for a backup (button on the Backups tab) or the code calls the writer
**Then** one backup is written: database content and the covers folder (`.staging` excluded), in a standard format that can be loaded into a MariaDB outside the instance (documented), with a manifest carrying the instance id, the mybibli version, the last migration and a checksum of the whole
**And** the file name follows a pattern that identifies this instance's backups (used by rotation, Rule #20 positive shape); the file is written under a temporary name, then renamed; permissions are owner-only
**And** the folder is never created by mybibli: missing → the request is refused with a clear message and nothing is written inside the container
**And** a round-trip test (back up → wipe → restore → compare every table and every cover) runs in CI (NFR49)
**And** writing a backup does not block catalog use (consistent snapshot without a global lock held for the whole write — the mechanism is chosen in the story)

#### Story 19.7: Scheduled backups and rotation

As the operator,
I want backups to happen on their own and old ones to go away,
So that I always have a recent copy without filling the disk.

**Covers:** FR179 (schedule), FR180, UX-DR45 (backup status)

**Acceptance Criteria:**

**Given** an interval set in Admin → System (a new K/V setting, whitelisted)
**Then** a background task writes a backup on that interval, skipping it when nothing changed since the previous one
**And** rotation keeps hourly backups 24 hours, then the last backup of each day (instance time zone) 14 days, and deletes only files matching this instance's pattern and id; a foreign backup is never deleted before it has been restored
**And** a missing folder means no backup, no crash, and a warning on the Health tab; the Health tab shows the last and next backup
**And** unit tests cover the rotation choice over a synthetic set of names (DST day included) and the skip-when-unchanged rule

#### Story 19.8: Restoring a backup

As an Admin,
I want to restore a backup present in the folder from the admin page,
So that a mistake or a lost day is undone without touching the NAS.

**Covers:** FR181, UX-DR46

**Acceptance Criteria:**

**Given** the Admin → Backups tab listing the backups present (date, this instance / another one, version, size)
**When** the Admin restores one through the UX-DR8 modal with explicit confirmation
**Then** its checksum is verified before anything is touched (a damaged or truncated file is refused); a backup from a newer version is refused; a file the container cannot read is reported with a clear message
**And** a safety backup of the current state is written first
**And** during the restore other requests are refused with a maintenance answer; afterwards the migrations bring an older backup up to date, every session is ended, and the covers match the restored database
**And** a restored foreign backup returns to normal handling as the story decides (#657)
**And** DB integration tests cover refusal of a damaged / newer backup and a full restore; an E2E case restores a backup written earlier in the spec and finds the spec's title back

#### Story 19.9: Cover / database consistency (closes #658)

As an Admin,
I want to find and repair covers that do not match the database,
So that no title points to a missing image and no stray file stays on disk.

**Covers:** FR182, UX-DR46

**Acceptance Criteria:**

**Given** the covers folder and the database
**Then** a check lists orphan files (`<digits>.jpg` at the folder root with no title, live or in the Trash) and titles whose local cover file is missing — it never considers `.staging/` or any other name (Rule #20)
**And** after the list is shown and confirmed in the UX-DR8 modal, orphans are deleted and missing covers cleared with a re-download queued
**And** each run writes an `admin_audit` row with its counts
**And** unit tests cover the name shape; an integration test builds both kinds of mismatch and repairs them; an E2E case runs the check

#### Story 19.10: Epic 19 smoke test (Foundation Rule #7)

As the project,
I want one end-to-end journey from a blank browser over what the epic built,
So that the epic is proven done.

**Covers:** Foundation Rule #7

**Acceptance Criteria:**

**Given** a blank browser with no injected cookie
**When** the test runs
**Then** it chains: `loginAs` → a title created by the spec → a backup written from the Backups tab → the title deleted → the backup restored through the modal → login again → the title back, its cover shown → the Health tab shows the backup and the watching panel
**And** no `waitForTimeout`; green under `CI=true npx playwright test --workers=2`; if this test fails, the epic is not done

#### Story 19.11: Documentation

As an operator who is not an IT specialist,
I want the manual to explain backup and restore step by step,
So that I can set it up and use it on the day I need it.

**Covers:** FR178–FR182 (documentation), retrospective v1.28.1 A4

**Acceptance Criteria:**

**Given** the user manual (English and French)
**Then** it explains the `./backups` mount for new and existing installs (with the `docker-compose.yml` line), the schedule and rotation, a step-by-step restore, moving a backup to another NAS, loading a backup into a test database (Rule #20 corpus), the permissions of the folder and the sensitivity of its content, the Health-tab watching panel and the cover check
**And** `docker-compose.yml` and `.env.example` carry the mount; the PDFs are rebuilt
**And** Rule #19 in `CLAUDE.md` names the manual's environment-variable table and the "current release" sentence of `website/roadmap.html` (A4)
**And** release documentation (Foundation Rule #19, v1.29.0, including the upgrade note on the new mount) is done at release time, not in this story

### Epic 20: Daily-use fixes for the wish list, series and locations

Usage feedback of 2026-11-25 asked for three small things: removing a wish list entry that is no longer wanted, sending a missing series position to the wish list, and describing where a storage location is. Two older findings go with them: expected tomes that a lowered total or a Trash restore leaves in states that creation refuses (#524), and a location tree that announces a keyboard pattern it does not implement (#700). No new dependency, one migration.

**FRs:** FR183–FR185
**NFRs:** none new (NFR3 CSP and NFR12 a11y unchanged)
**UX-DRs:** UX-DR47
**Issues:** #714, #715, #716, #524, #700 (the visible part: the tree pattern and the stale parent after a deletion)

**Release.** v1.29.0, shipped together with Epic 19 after both retrospectives.

**What the issues did not say.**
- #714: the "✓ Bought" button already removes an entry (list, mobile card, entry page). What is missing is a "Remove" that is not "Bought". The current modal also claims the entry can be restored from the Trash; `wishlist_items` is in neither `ALLOWED_TABLES` nor `PURGE_DELETION_ORDER`, so it cannot.
- #524: story 11-11 already lists these tomes under "Expected tomes to review". What is left is preventing the two states: the hand edit of a series total (it compares the total with the owned count only) and the title restore (`TrashService::detect_restore_conflicts` has no `titles` arm). The `series_update` proposal already refuses a total below a live expected tome (story 15-4).
- The series and location forms are plain POST forms: a refusal comes back as a bare 400 fragment. Rule #3 asks for the message next to the field, so 20.3 and 20.4 re-render their form with the error, as `routes/series_expected_tomes.rs::render_form` does.
- `templates/pages/location_edit.html` has a hard-coded English "← Back"; 20.4 puts it through `t!()`.
- French copy says "wish list" everywhere; the copy below keeps that term.

**Decisions (project lead, 2026-11-26).**
- D1: a separate "Remove" next to "Bought", each with its own modal copy and audit action (`wishlist_removed`, `wishlist_bought`). The scan banner keeps the "bought" modal (a scanned ISBN means the book is in hand).
- D2: fix the modal text — a removed entry cannot be restored. Putting wish list items in the Trash (and purging removed rows) is a change request of its own if wanted.
- D3: after Confirm, keep the full reload to `/wishlist` (`HX-Redirect`).
- D4: a gap sent to the wish list records an expected tome first, in one form and one transaction (tome + wish list entry).
- D5: after saving, the librarian is back on the series page, with the success entry and its link in `#series-feedback`.
- D6: the title is pre-filled "{series}, tome {position}", editable.
- D7: a series total below a live, unsettled expected tome is refused, next to the total field, naming the highest position.
- D8: restoring a title onto a position an expected tome took meanwhile succeeds; the tome is settled when it carries the title's ISBN, otherwise an information line links to the series.
- D9: the location description is edited on the edit form only and shown on `/location/{id}` only (not in the tree, not searched); 500 characters, plain text; `GET /api/v1/locations` returns it; MCP unchanged.
- D10: the location tree becomes a nested list with disclosure buttons; no ARIA tree.
- D11: the copy below (EN and FR; DE and IT translated in the stories and reviewed like the others).
- D12: Epics 19 and 20 get two short retrospectives on the same day, before the v1.29.0 cut (Rule #8).

**Sequencing.** 20.1 and 20.4 can start at once. 20.2 → 20.3 (shared `src/routes/series.rs`). 20.5 after 20.4 (shared `src/routes/locations.rs`). Then 20.6 (epic smoke, Rule #7) → 20.7 (documentation, merged with or after 19.11) → retrospectives → release v1.29.0.

**Couplings (Rule #24).**
- **Locale files** `locales/{en,fr,de,it}.yml`: every story adds keys, each only in its own block (`wishlist:`, `expected_tome:`, `series:`, `location:`), so rebases stay trivial. Run `cargo test --test integration locale_parity::` after each rebase.
- **`src/routes/series.rs`**: 20.2 touches `series_detail_page` (success entry after the combined form); 20.3 touches `update_series` / `edit_series_form`. Different functions, same file: 20.3 rebases on 20.2.
- **Series page**: 20.2 changes `templates/components/series_gap_grid.html`. 20.3 does not touch the grid or `series_detail.html`; it changes `series_form.html`. The "Expected tomes to review" section stays as it is.
- **`src/routes/series_expected_tomes.rs`**: only 20.2 touches it. 20.3 adds its rule in `services/series.rs` and `models/expected_tome.rs`, not in the routes.
- **`src/routes/locations.rs`**: 20.4 touches `LocationEditTemplate`, `LocationDetailTemplate`, the update form and its handler. 20.5 touches `render_tree_html` / `render_node_at_depth` / `delete_success_response`. `LocationModel` gains a field in 20.4; the tree code reads other fields only. 20.4 does not touch `templates/pages/locations.html`; 20.5 changes its tree container.
- **E2E specs**: `tests/e2e/specs/journeys/locations.spec.ts` and `tests/e2e/specs/accessibility-full.spec.ts` select `[role="treeitem"]` (about 20 places); 20.5 owns those edits. 20.1, 20.2, 20.3 and 20.4 each put their cases in a new spec with its own `specIsbn` id, so no shared spec is edited by two stories.
- **`wishlist.rs` / `WishlistItemModel`**: 20.1 changes the list, detail and modal code. 20.2 adds `WishlistItemModel::create_in` (connection variant) in `models/wishlist.rs`. Different functions; 20.1's E2E data must not use a title or ISBN that 20.2's dedup (ISBN, or title + note) would match.
- **Manual and PDFs**: 19.11 and 20.7 both edit `docs/manual/{en,fr}/*.tex` and rebuild the PDFs. 20.7 goes after 19.11's merge, or the two are done as one story, so the PDFs are rebuilt once.
- **`sprint-status.yaml`**: the `epic-20` block is added by a chore PR (Rule #16), before 20.1. Each story PR then changes its own line plus `last_updated`; that header conflicts on every rebase, so take `main`'s and rewrite it.
- **Migration and backups**: 20.4's migration is additive (`description` NULL). A v1.28 backup restored by 19.8 goes through the migrations and gets the column. The 19-6 dump takes every column; `tests/backup_round_trip.rs` covers it once a location in its fixture has a description.

**Stories:**

#### Story 20.1: Remove an entry from the wish list (closes #714)

As a librarian,
I want to remove a wish list entry I no longer want, without saying I bought it,
So that the list holds only books I still want, and its history says what really happened.

**Covers:** FR183

**Acceptance Criteria:**

**Given** the `/wishlist` list (table row and mobile card) and an entry page `/wishlist/{id}`, as a Librarian or Admin
**Then** each entry shows two actions: "Bought" (unchanged) and "Remove", each with an accessible name that includes the entry's title
**When** "Remove" is used
**Then** the UX-DR8 modal opens in `#modal-slot` with the "remove" copy and a "Remove" confirm button; scanner-guard protects it (no `hx-confirm=`)
**And** on Confirm the entry is soft-deleted (`WishlistItemModel::soft_delete`, version-guarded); an `admin_audit` row `wishlist_removed` is written (the "Bought" path keeps `wishlist_bought`); the browser goes to `/wishlist` and the entry is gone
**And** neither modal claims a Trash restore any more
**And** an entry already removed in another tab answers, inside the modal, a message that says so and what to do; an E2E case asserts it (Rule #3)
**And** Anonymous sees neither action; `DELETE /wishlist/{id}` stays Librarian-gated
**And** the scan banner's "Remove from wish list" opens the "bought" modal as it does today
**And** the modal route takes `?action=remove|bought` (default `bought`); an unknown value falls back to "bought" (positive shape, Rule #20)
**And** unit tests cover the copy per action and the absence of any Trash claim in the four locales; a DB integration test covers the two audit actions and a stale-version delete that writes nothing; an E2E spec (`wishlist-remove.spec.ts`) removes from the list and from the entry page, checks a sibling stays (Rule #23), covers the refusal case and runs axe on `/wishlist`

#### Story 20.2: Send a missing series position to the wish list (closes #715)

As a librarian looking at a series,
I want to add a missing position to the wish list from the series grid,
So that I do not retype the series and the tome number on `/wishlist/new`.

**Covers:** FR184

**Acceptance Criteria:**

**Given** a series page whose grid shows a plain gap (a missing position with no expected tome), as a Librarian or Admin
**Then** the gap offers "Add to wish list" next to "Name this tome", with an accessible name that includes the position
**When** it is used
**Then** the expected-tome form opens in "wish list" mode (`/series/{id}/expected-tomes/new?position=N&wishlist=1`): the position is pre-filled, the title is pre-filled with "{series}, tome N" (editable), the ISBN is optional, and a help line says the tome is also recorded as expected
**And** on save, one transaction locks the series row by primary key (the existing lock order: series → tomes; no new `FOR UPDATE`, Rule #22), creates the expected tome (`ExpectedTomeService::create_in`) and the wish list entry (`WishlistItemModel::create_in`, note = `wishlist_note`), with the same dedup as the expected-tome path: ISBN, or title + note
**And** the browser returns to the series page; `#series-feedback` shows "… was added to your wish list" with a link to the entry (`?wishlist_item={id}`, checked server-side), and the gap now shows the expected tome
**And** a position already on the wish list (same ISBN, or same title + note) creates nothing, neither entry nor tome, and answers with a link to the existing entry
**And** an ISBN a live title already holds answers the existing "already in your catalog" message, and nothing is added
**And** every refusal is shown next to its field, with the values typed kept: blank title, invalid ISBN, a position held or out of range because the series changed meanwhile (`ExpectedTomeError::localized`)
**And** a series deleted meanwhile answers the "not found" page; Anonymous sees no action
**And** the query parser accepts `wishlist=1` only (positive shape); the wish list dedup and messages are shared by the two paths (DRY)
**And** a DB integration test covers the combined create, both dedups, a failed wish list insert leaving no tome, and the lock scope (the combined create on series A does not wait on a tome write of series B); an E2E spec (`series-gap-wishlist.spec.ts`) adds a gap from a series it created, checks the feedback link, the named gap and the entry on `/wishlist`, the existing-entry answer, and the blank-title refusal next to the field

#### Story 20.3: Expected tomes stay consistent with the series total and Trash restores (closes #524)

As a librarian,
I want the series edit and the Trash restore to stop leaving expected tomes in states their creation refuses,
So that the series page and the agent see a consistent series.

**Covers:** fix (#524)

**Acceptance Criteria:**

**Given** a closed series with a live, unsettled expected tome at position P
**When** a librarian saves the series form with a total below P (or switches it to closed with such a total)
**Then** the save is refused; the form is shown again with the values typed and the message next to the total field, naming the highest such position
**And** the check runs in one transaction that locks the series row by primary key first, then reads the tomes without a locking read; tome creation also locks the series row first, so the two serialise (Rule #22); a lock-scope test is written with the query
**And** the existing refusals of the form (name required, duplicate name, total required, total below owned count) are shown the same way, next to their fields
**Given** a title in the Trash whose `title_series` row is still live, and an expected tome created meanwhile at that position
**When** an Admin restores the title from the Trash
**Then** the restore succeeds; `ExpectedTomeService::settle_for_title_id` then records the settlement when the tome carries the title's ISBN (positive shape, Rule #20); otherwise the restore answer adds an information line that names the series, the position and the tome, with a link to the series page, where the tome is listed under "Expected tomes to review"
**And** a restore that touches no expected tome answers exactly as today
**And** DB integration tests cover: lowering below a tome refused and the row unchanged; lowering to exactly P accepted; a settled tome not blocking; the race (tome creation at position 5 against a total lowered to 4 on two connections, one wins, the end state is consistent); the lock scope; the restore with an equal and with a different ISBN; an E2E spec (`series-total-tomes.spec.ts`) covers the refusal next to the total field and the restore information line with its link

#### Story 20.4: A description for a storage location (closes #716)

As a librarian,
I want to describe where a storage location is,
So that anyone can find "the left bookcase, top shelf, behind the door".

**Covers:** FR185

**Acceptance Criteria:**

**Given** a migration adding `storage_locations.description TEXT NULL` (additive, no default text)
**Then** the edit form `/locations/{id}/edit` offers an optional multi-line "Description" field with a help line; blank saves `NULL`; the text is trimmed and stored as typed (no rewriting, Rule #20); the create forms are unchanged
**And** more than 500 characters is refused next to the field, with the values typed kept (Rule #3)
**And** the location page `/location/{id}` shows the description under its heading, escaped by Askama, line breaks kept (`whitespace-pre-line`), never as HTML; nothing is shown when it is empty; the tree and the search do not show it
**And** `GET /api/v1/locations` returns `description` (null when unset), documented in the API chapter; MCP is unchanged
**And** the edit page's "← Back" goes through `t!()`
**And** a backup written by 19-6 and restored by 19-8 keeps the description (the round-trip fixture has one)
**And** unit tests cover the length check (500 accepted, 501 refused, blank → `None`) and the escaping of `<b>` on the location page; a DB integration test covers save, clear and a version conflict; an E2E spec (`location-description.spec.ts`) sets, reads and clears a description on a location it created, covers the 501-character refusal next to the field and runs axe on the edit page

#### Story 20.5: The location tree says what it does (closes the visible part of #700)

As a keyboard or screen-reader user on `/locations`,
I want the tree to behave the way it is announced,
So that the keys I press do what the page told me they would.

**Covers:** fix (#700), UX-DR47

**Acceptance Criteria:**

**Given** `/locations`
**Then** the locations are a nested list (`<ul>` / `<li>`, one list labelled by the page heading); no `role="tree"`, `treeitem` or `group` remains
**And** each location with children has a disclosure button before its link: `aria-expanded`, `aria-controls` = its child list, and an accessible name that includes the location name; the collapsed state still persists in `localStorage` (`locations-tree-toggle.js`)
**And** Tab reaches, in order, each row's disclosure button, link, add, edit and delete controls; nothing needs arrow keys
**And** deleting a location's last child updates its parent at once: the disclosure button and the empty child list go, the icon becomes the leaf icon (server OOB in `delete_success_response`); a deletion that leaves other children changes nothing else
**And** after a deletion, focus goes to the parent's link (or "Add a root location" for a root), as 19-1 does, with the `data-modal-focus-fallback` selector updated to the new markup (Rule #21)
**And** axe passes on `/locations` with nested, collapsed and expanded rows; the templates audit still passes
**And** unit tests check the rendered tree (no tree roles; a parent's button points at an existing id; a leaf has none; the parent OOB only for a last child); E2E cases cover the Tab order through one row, Enter and Space on the disclosure button with `aria-expanded` following, the last-child deletion without a reload and the collapse kept across a reload; `locations.spec.ts` and `accessibility-full.spec.ts` select rows by `#tree-node-{id}` / `li[data-tree-node-id]`

#### Story 20.6: Epic 20 smoke test (Foundation Rule #7)

As the project,
I want one end-to-end journey from a blank browser over what the epic built,
So that the epic is proven done.

**Covers:** Foundation Rule #7

**Acceptance Criteria:**

**Given** a blank browser with no injected cookie
**When** the test runs
**Then** it chains: `loginAs` → a closed series of total 4 with one title, created by the spec → a gap sent to the wish list from the grid → the entry found on `/wishlist`, then removed through "Remove" → the series total lowered below that expected tome and refused next to the field → a location created by the spec, given a description, read on its page → the location tree reached by keyboard, a parent collapsed and expanded with Enter
**And** it asserts only on its own rows (Rule #23); no `waitForTimeout`; green under `CI=true npx playwright test --workers=2`; if this test fails, the epic is not done (`epic20-smoke.spec.ts`, its own `specIsbn` id)

#### Story 20.7: Documentation

As a librarian reading the manual,
I want it to describe the new actions,
So that I find them without asking.

**Covers:** FR183–FR185 (documentation)

**Acceptance Criteria:**

**Given** the user manual (English and French)
**Then** `03-usage.tex` describes "Remove" versus "Bought" on the wish list, sending a gap to the wish list, the location description, and the total rule for expected tomes; `11-api-integrations.tex` documents `description` in `GET /api/v1/locations`; `06-roles-permissions.tex` is checked for the new actions (Librarian+)
**And** `CLAUDE.md` Key Patterns: "Expected tomes" gains the hand-edit total rule and the restore settlement; a short note describes the location tree as a disclosure list (no ARIA tree)
**And** the PDFs are rebuilt once, after 19.11 (or 19.11 and 20.7 are one story)
**And** release documentation (Foundation Rule #19, v1.29.0) is done at release time, not in this story

**Approved copy (EN / FR).** Field refusals are short; operation errors follow "what happened → why → what you can do" (`docs/error-message-style.md`). DE and IT are translated in the stories.

*20.1 Wish list*

| Key | EN | FR |
|---|---|---|
| `wishlist.action_remove` | Remove | Retirer |
| `wishlist.action_remove_named` (aria-label) | Remove “%{title}” from the wish list | Retirer « %{title} » de la wish list |
| `wishlist.action_bought_named` (aria-label) | Mark “%{title}” as bought | Marquer « %{title} » comme acheté |
| `wishlist.remove_modal_title` | Remove “%{title}” from the wish list? | Retirer « %{title} » de la wish list ? |
| `wishlist.remove_modal_body` | The entry leaves the wish list. It cannot be restored: add it again if you change your mind. | L’entrée quitte la wish list. Elle ne peut pas être restaurée : ajoutez-la à nouveau si vous changez d’avis. |
| `wishlist.delete_modal_body` (fixed, "bought") | The entry leaves the wish list. It cannot be restored afterwards. | L’entrée quitte la wish list. Elle ne pourra pas être restaurée ensuite. |
| `wishlist.already_removed` | This entry is no longer on the wish list. It was probably removed in another tab or by another librarian. Reload the list to see it as it is now. | Cette entrée n’est plus dans la wish list. Elle a sans doute été retirée dans un autre onglet ou par un autre bibliothécaire. Rechargez la liste pour la voir à jour. |

*20.2 Gap to the wish list*

| Key | EN | FR |
|---|---|---|
| `expected_tome.gap_add_to_wishlist` | Add to wish list | Ajouter à la wish list |
| `expected_tome.gap_add_to_wishlist_named` (aria-label) | Add tome %{position} to the wish list | Ajouter le tome %{position} à la wish list |
| `expected_tome.form_title_wishlist` | Add tome %{position} to the wish list | Ajouter le tome %{position} à la wish list |
| `expected_tome.wishlist_form_help` | mybibli also records this tome as expected in the series, so the gap shows its title. | mybibli enregistre aussi ce tome comme attendu dans la série : la case manquante affiche alors son titre. |
| `expected_tome.wishlist_title_prefill` | %{series}, tome %{position} | %{series}, tome %{position} |
| `expected_tome.wishlist_save` | Add to wish list | Ajouter à la wish list |

Reused unchanged: `wishlist_added`, `wishlist_already`, `wishlist_open`, `wishlist_owned`, `wishlist_note`, `error.title_required`, the position and ISBN refusals of `ExpectedTomeError`.

*20.3 Series total and restore*

| Key | EN | FR |
|---|---|---|
| `series.total_below_expected` (field) | Total must be at least %{position}: an expected tome is recorded at position %{position}. | Le total doit être d’au moins %{position} : un tome attendu est enregistré à la position %{position}. |
| `admin.trash.restore_tome_to_review` | “%{title}” is back at position %{position} of “%{series}”, where an expected tome was recorded meanwhile. Check it under “Expected tomes to review” on the series page. | « %{title} » retrouve la position %{position} de « %{series} », où un tome attendu a été enregistré entre-temps. Vérifiez-le sous « Tomes attendus à revoir » sur la page de la série. |
| `admin.trash.restore_tome_settled` | The expected tome at position %{position} of “%{series}” now counts as owned. | Le tome attendu à la position %{position} de « %{series} » compte désormais comme possédé. |
| link label | Open the series | Ouvrir la série |

Existing refusals shown next to their fields from now on (copy unchanged): `series.name_required`, `series.name_duplicate`, `series.total_required_for_closed`, `series.total_below_owned`.

*20.4 Location description*

| Key | EN | FR |
|---|---|---|
| `location.description_label` | Description | Description |
| `location.description_help` | Optional. Where to find it, for example “left bookcase, top shelf, behind the door”. | Facultatif. Où le trouver, par exemple « bibliothèque de gauche, étagère du haut, derrière la porte ». |
| `location.description_too_long` (field) | Description must be at most 500 characters. | La description doit compter au plus 500 caractères. |
| `location.back_to_tree` (replaces "← Back") | Back to locations | Retour aux emplacements |

*20.5 Location tree*

| Key | EN | FR |
|---|---|---|
| `location.tree.toggle_named` (aria-label; state from `aria-expanded`) | Locations inside %{name} | Emplacements dans %{name} |

`location.tree.toggle` ("Toggle subtree" / "Afficher / masquer la sous-arborescence") is removed once unused.

### Epic 21: Closing the backlog

After v1.29.0 the tracker held 52 open issues, about 35 of them deferred review findings. The epic 19 and 20 retrospectives (2026-11-27) sent several of them to "the next epic"; the project lead chose on 2026-12-05 to spend one epic closing issues rather than adding features. No new feature, no new dependency, no migration expected.

**FRs:** none new
**NFRs:** none new
**UX-DRs:** none new
**Issues:** #735, #744, #756, #752, #743, #732, #761, #737, #757, #758, #697, #760, #723, #713, #699, #702, #703, #704, #661, #665, #667, #669, #672, #679, #759, #555, #552

**Release.** v1.30.0 at the close of the epic, after its retrospective.

**Scope (project lead, 2026-12-05).**
- In: the retrospective commitments (#735 first, #744, #743 + #732, #761 then #737, #757, #758, #760, #759, one "drain the Lows" story), plus the anonymous-session hardening (#699, #702, #703, #704), the latent E2E flake (#723, #713), the shared test state (#697), the manual's log-level paragraph (#552) and the error-copy outliers of #555.
- Drain the Lows (Rule #24): the oldest lots first, the epic 17 findings (#661, #665, #667, #669, #672, #679). Each lot is closed at the end of its story: its items are fixed or explicitly accepted in a closing comment.
- Out: feature requests (#749, #655, #591, #589, #492, #504), the major upgrades (sqlx 0.9 — #681 stays open for it), htmx 4; the review-finding lots of epics 15, 16, 19 and 20 not named above.
- Closed by decision the same day, without code: #550 (CI on `main` and pull requests only), #627 (next-key lock on the adjacent series' tomes: waits, never cycles).

**What the issues did not say.**
- #702 (lazy minting): every full page embeds the CSRF token (`layouts/base.html`), so a cookieless GET of a page still needs a token. Lazy minting saves the row on answers that carry no token (redirects, 304, JSON, 404, `HEAD`), not on page views. A row-free anonymous token (signed, double-submit) would save those too, but it changes the threat model's § 5.12 and the #37 recovery; it is not proposed here (D10).
- #703 falls out of lazy minting: the failed-login page carries a token, so it gets a row and a cookie again.
- #737: the tree's count is built with `format!` in `routes/locations.rs::render_node_at_depth`; the plural convention of the locale files is the `_one` / `_other` pair (`print_count_one`).
- #732: `LocationService` builds its refusals with `t!()` without a locale; moving them onto the form passes the request locale.
- #555 item 3: of the 13 `proposals.edit_error_*` field hints, 11 start with a capital and end without a full stop ("Series name is required"); that is the convention proposed.
- #756: the backup lists the covers after the database snapshot; a cover of a title created after the snapshot can be archived.

**Decisions (project lead, 2026-12-05, all approved as proposed).** (Rule #25 checklist: (a) no new file holds a secret; (b) clocks: no new time rule — 21.2 runs inside the existing purge and backup timings; (c) thresholds: none new; (d) the new count text is visible, not an `aria-label`; (e) no new URL naming a record.)
- D1 (#735): the image is built with the commit (`GIT_SHA` build argument, `unknown` when absent); `/health` shows it; `scripts/e2e-reset.sh` compares it with `git rev-parse HEAD` and rebuilds `--no-cache` only on a mismatch or on `unknown`. The rule in CLAUDE.md (rebuild `--no-cache` when switching worktrees) goes.
- D2 (#744): the purge — scheduled, at startup, and the Trash's permanent delete — removes the cover file of each title it hard-deletes: own shape only (`<id>.jpg`, a regular file at the folder root, Rule #20), after the commit, never while the backup guard is held (then left for the cover check), a failed removal logged and never failing the purge. Counted in the purge's `admin_audit` row.
- D3 (#756): a backup archives only the covers of titles its database snapshot knows (id below the next title id read inside the snapshot); a cover downloaded during the backup goes into the next one. No change to the archive format.
- D4 (#752): a check that cannot read the next title id says so on its own line (copy below) instead of the "another database" line; a repair interrupted by an error refreshes the result with the counts reached.
- D5 (#743, #732): on a version conflict, the series and location forms re-render (409 → the form, status 409) with the stored values, the new version and the conflict message above the form; every location refusal (name required, invalid type, a parent creating a cycle, organisational with volumes) re-renders the form (422) with its message under its field and the typed values kept; the page heading keeps the stored name. A location or series deleted meanwhile keeps the not-found page. Field refusal copy is unchanged.
- D6 (#737): the tree count reads "3 volumes" / "1 volume" in full, with a plural (copy below), instead of "3 vol".
- D7 (#761): the templates audit refuses, in production Rust markup, a literal word next to an interpolation inside an HTML text node built with `format!`; deliberate cases go through a named allowlist, empty at the start.
- D8 (#699): a state-changing request whose `session` cookie resolves to no row is treated like a cookieless one (#696): no row, no cookie, the "session expired" refusal and `/login?next=`. `POST /login` stays exempt.
- D9 (#702, #703): lazy minting — the anonymous row is written only when the response carries the CSRF token or sets the cookie; the three special cases of #696 are kept only where lazy minting does not cover them. A failed login page gets its row and cookie back.
- D10: no row-free anonymous token in this epic (see above).
- D11 (#704): an IPv4-mapped peer is matched against every trusted IPv6 network as its mapped form as well as against the IPv4 networks; nothing visible.
- D12 (#661 item 1): a lowercase L-code (`l0042`) is read as `L0042` everywhere a V-code is already read case-blind (positive shape: `[lL]` + exactly 4 digits), never rewritten otherwise; the duplicate-scan guard compares codes case-blind.
- D13 (#667): `GET /api/v1/titles?q=%23<id>` answers an empty page for `page > 1`; the web type-ahead is unchanged.
- D14 (#555): `expected_tome.conflict` stays a two-part message and the style guide gets a line describing such pairs. *Replaced on 2026-12-05 (found in 21.9): the lower-case `proposals.edit_error_*` hints are shown after the field's name (`%{field}: %{hint}`), so they keep their lower case — no capital after the field's name; a hint shown alone starts with a capital. The rule goes into the style guide; no text changes.*
- D15 (#552): the manual says the log level is set in Admin → System → Logging; `MYBIBLI_LOG_LEVEL` applies only until the first boot has stored it. No code change.
- D16 — accepted without code, said in each closing comment: #665 (all four items), #667 (type-ahead per prefix, `#42` always an id, reading order, coverage), #669 items 1–6 (item 7 was fixed by story 19-4), #672 items 1, 4–8, #679 items 4, 8, 9.
- D17: the copy below (EN and FR; DE and IT translated in the stories and reviewed like the others).

**Sequencing.** 21.1 alone, before anything else (its fix is what makes the later local E2E gates trustworthy). Then three lines: 21.5 → 21.7 (both touch the test state of `src/middleware/csrf.rs`); 21.3 → 21.4 → 21.8 (`src/routes/locations.rs`, then `src/templates_audit.rs`); 21.2, 21.6 and 21.9 on their own. Then 21.10 (epic smoke, Rule #7) → 21.11 (documentation) → retrospective → release v1.30.0.

**Couplings (Rule #24).**
- **`src/routes/locations.rs`**: 21.3 owns the update handler and the edit page; 21.4 owns `render_node_at_depth`. Different functions; 21.4 rebases on 21.3.
- **`src/templates_audit.rs`**: 21.4 adds the `format!` text check; 21.8 adds the `field_refusal` slot-id check (#679 item 5) after it.
- **Test state**: 21.5 moves 29 copies of `state_with_pool` / `build_state` into `tests/common/` and `src/lib.rs`; a story adding a test crate after it uses the shared builder. 21.7 edits `src/middleware/csrf.rs` and `src/middleware/auth.rs` tests, after 21.5.
- **E2E helpers**: 21.6 owns `tests/e2e/helpers/` (the sweep, `confirmModal`, the grep gate) and the specs listed in #723 / #713. The other stories put their cases in new specs, each with its own `specIsbn` id and `VCODE_BLOCKS` entry, and click a modal Confirm through `expectHtmxProcessed`.
- **Locale files**: each story adds or rewords keys in its own blocks only (21.2 `admin.covers`, 21.3 `series` / `location`, 21.4 `location.tree`, 21.8 `feedback` / `error.isbn`, 21.9 `contributor.error`, `error.restore`, `proposals`). Run `cargo test --test integration locale_parity::` after each rebase.
- **Backup code**: only 21.2 touches `src/services/backup/` (the covers listing) and the purge.
- **`src/routes/catalog.rs` / `catalog_code.rs`**: only 21.8.
- **`docs/auth-threat-model.md`**: only 21.7. **Manual and PDFs**: only 21.11.
- **`sprint-status.yaml`**: the `epic-21` block is added by this planning PR (Rule #16); each story PR changes its own line plus `last_updated` (take `main`'s header on rebase and rewrite it).

**Stories:**

#### Story 21.1: The served build is the branch's (closes #735)

As the maintainer,
I want a local E2E gate to run the code of the branch it checks,
So that a green gate means something, without rebuilding everything each time.

**Covers:** tooling (epic 19 retro A1)

**Acceptance Criteria:**

**Given** the `Dockerfile` and `scripts/e2e-reset.sh`
**Then** the image takes a `GIT_SHA` build argument (`unknown` when absent), compiled in, and `/health` shows it
**And** `e2e-reset.sh` passes `git rev-parse HEAD` (plus a `-dirty` mark when the tree has changes), reads `/health` once the stack is up, and rebuilds with `--no-cache` then restarts on a mismatch or on `unknown`; a match leaves the cached build alone
**And** the CI build passes the commit as well; the release image shows its tag's commit
**And** a unit test covers the `/health` field; a shell check (`bash -n` + a dry run of the comparison) covers the script; the CLAUDE.md "build `--no-cache` when switching worktrees" sentence is replaced by the new behaviour
**And** shown once by hand: two worktrees on different commits, each reset serves its own commit

#### Story 21.2: The purge takes the cover files with it (closes #744, #756, #752)

As the person running the library,
I want purged titles to leave no cover file behind, and the cover check to say exactly what it saw,
So that the covers folder stays in step with the database without repairs.

**Covers:** D2, D3, D4

**Acceptance Criteria:**

**Given** a title with a cover `<COVERS_DIR>/<id>.jpg` that is hard-deleted by the scheduled purge, the startup purge or the Trash's permanent delete
**Then** after the commit its cover file is removed when it is exactly `<id>.jpg`, a regular file at the folder root; a link, a directory, `.staging/` or any other name is never touched
**And** a rollback removes nothing; a failed removal is logged (`warn`) and the purge still succeeds; while the backup guard is held the removal is skipped and logged, and the cover check lists that file afterwards
**And** the purge's `admin_audit` row counts the files removed and skipped
**And** a backup archives only covers whose id is below the next title id read inside its snapshot; the archive format and manifest are unchanged; `tests/backup_round_trip.rs` still passes and a new test covers a cover written after the snapshot
**And** a cover check that cannot read the next title id shows the D4 line instead of "another database"; an error during a repair leaves the result showing the counts reached
**And** unit tests cover the shape filter and the guard-held skip; DB tests cover each purge path removing the file and a rollback keeping it; an E2E case permanently deletes a title with a cover and then gets 404 on its `/covers/<id>.jpg`

#### Story 21.3: Series and location forms answer on the form (closes #743, #732)

As a librarian,
I want every refusal of the series and location forms on the form, next to what caused it,
So that I see why my change was not saved, and my typing is not lost.

**Covers:** D5

**Acceptance Criteria:**

**Given** the series edit form and the location edit form
**When** the stored version changed since the form was opened
**Then** the form re-renders with the stored values and the new version, the conflict message above the form (copy below), status 409; a series or location deleted meanwhile keeps the not-found page
**And** on the location form, an empty name, an invalid type, a parent creating a cycle and an organisational flag on a location holding volumes each re-render the form (422) with the message under its field, the typed values kept and the heading showing the stored name
**And** every location refusal is rendered in the request locale; `find_all_tree` / `find_children` propagate a decode error instead of `.unwrap_or(None)`
**And** unit tests cover each refusal's field placement; an E2E spec (`forms-on-form.spec.ts`) submits each refused value and a stale version for both forms and asserts the message next to its field (Rule #3)

#### Story 21.4: Visible text built in Rust is translated (closes #761, #737)

As a librarian reading mybibli in French, German or Italian,
I want no English left in markup built by the server,
So that every page reads in my language.

**Covers:** D6, D7

**Acceptance Criteria:**

**Given** `src/templates_audit.rs`
**Then** a new check refuses, in the production part of `src/**/*.rs`, a `format!` string holding an HTML text node in which a literal word sits next to an interpolation; a named allowlist holds deliberate cases (empty at the start, each entry commented)
**And** the check is run on today's tree; every hit is fixed in this story or listed with its reason in the story file
**And** the location tree's count uses `location.tree.volume_count_one` / `_other` (copy below)
**And** the audit's own test proves it refuses a planted case and accepts a translated one; an E2E case reads the count on `/locations` in English and French

#### Story 21.5: One test state, and no test reading another test's database (closes #757, #758, #697)

As the maintainer,
I want tests that build the application one way and cannot be broken by another test or another epic's migration,
So that a red test points at real code.

**Covers:** epic 19 retro A2, A3; Rule #1

**Acceptance Criteria:**

**Given** the test crates under `tests/` and the two `src/` unit modules
**Then** `state_with_pool` / `build_state` exist once in `tests/common/` (adjustments as `with_*` helpers) and once as `#[cfg(test)]` in `src/lib.rs`; no other copy remains
**And** a test reads every file under `tests/` and refuses an `information_schema` query without a database filter (`DATABASE()`, `TABLE_SCHEMA = ?`, `DB =`); `tests/api_key_revocation_lock_scope.rs` gets `AND DB = DATABASE()`
**And** `tests/backup_restore.rs` derives the newest migration from `sqlx::migrate!("./migrations")`; no test names it by hand
**And** no test changes behaviour: the full unit and DB integration suites are the gate (under `mem-guard`)

#### Story 21.6: A sturdier E2E suite (closes #760, #723, #713)

As the maintainer,
I want the E2E helpers language-proof and every modal Confirm clicked once HTMX has wired it,
So that the suite does not fail for reasons unrelated to the code.

**Covers:** epic 20 retro B1

**Acceptance Criteria:**

**Given** `tests/e2e/helpers/` and the specs listed in #723 and #713
**Then** every helper selects by id or role, and any text matcher accepts EN and FR; a CI grep gate in the e2e job refuses English-only literals in helpers (`getByText("…")`, `name: "…"`), regexes naming both languages pass
**And** one helper `confirmModal(page)` (`expectHtmxProcessed` + click) is used by every spec that clicks a `#modal-slot` Confirm; a grep gate refuses a bare click on `[data-modal-confirm]` in specs
**And** the five #713 items are fixed: the pending-proposal reads go by id; the auto-proposed L-code cases use their own codes; the false-green branches assert something or go; `vcode-literals.sh` reads single-quoted constants; specs with fixed non-V data are listed in the story file, and those cheap to convert derive their data from `vcodeSlot()`
**And** `npx tsc --noEmit` passes; three full runs under `CI=true npx playwright test --workers=2` are green with no flaky test

#### Story 21.7: Anonymous sessions only when used (closes #699, #702, #703, #704)

As the person running the library,
I want a visitor or a probe to create a session row only when the answer needs one,
So that a client looping without cookies cannot grow the sessions table or starve the pool.

**Covers:** D8, D9, D11

**Acceptance Criteria:**

**Given** `src/middleware/auth.rs` and `src/middleware/csrf.rs`
**Then** a state-changing request whose cookie resolves to no row (bogus, purged, replayed) mints nothing and gets the same refusal as a cookieless one (`no_session_cookie`, `/login?next=`); `POST /login` stays exempt
**And** a cookieless GET writes its anonymous row only when the response carries the CSRF token or sets the cookie; a redirect, a 304, a JSON or a 404 answer writes none; a failed login page sets a cookie and stores its row
**And** the special cases of #696 that lazy minting covers are removed, the others are kept with a comment saying why
**And** an IPv4-mapped peer matches a broad trusted IPv6 network (`::/0`, `::ffff:0:0/80`); a startup `info` line lists the networks as understood
**And** `docs/auth-threat-model.md` § 5.12 and the #37 notes describe the new behaviour
**And** unit and router tests count `sessions` rows for each case; an E2E case deletes its own session row (through a purged cookie) and checks that the next form submit leads to the login page with the "session expired" entry

#### Story 21.8: Drain the Lows — scan and forms (closes #661, #665, #667, #669, #672, #679)

As a librarian,
I want the small faults found in the epic 17 reviews fixed,
So that scanning and typing codes behave the same in every case.

**Covers:** D12, D13, D16 (Rule #24 "drain the Lows")

**Acceptance Criteria:**

**Given** the items of the six issues
**Then** fixed: #661 items 1, 2, 3, 5 (lowercase L-codes read as L-codes; the duplicate-scan guard case-blind; a `POST /loans` route test with `v0042`; the catalog scan's code messages in the request locale); #667 API answer for `page > 1`; #669 items 8 (a prefixed ISBN with a wrong check digit reaches the checksum message), 9 (that message in the request locale), 10 (the expected-tome form names a check-digit error), 11 (refusals logged below `error`), 12 (a separator-only ISBN refused on the wish list); #672 items 2 and 3 (`create_from_code` takes the request locale; the post-save display shows ISSN and UPC); #679 items 1, 2, 3, 5, 10 (`aria-invalid` on a refused field; the slot emptied when a request starts, the "keep as entered" box kept; the UPC slot emptied on a media-type change; the audit checks every `field_refusal` slot id exists in a template; `hx-sync="this:replace"` on the wish list preview)
**And** the other items are accepted (D16), each named in its issue's closing comment
**And** each fix has its unit test; the visible ones have an E2E case (lowercase L-code on `/catalog`, the prefixed ISBN with a wrong check digit, `aria-invalid` set and cleared)

#### Story 21.9: Error messages that say what to do (closes #759, #555)

As a librarian,
I want every error to say what happened, why, and what I can do,
So that I am never left with a dead end.

**Covers:** D14, D17, Rule #9

**Acceptance Criteria:**

**Given** the keys below in the four locales
**Then** they read as approved; `proposals.edit_error_*` follow D14; `docs/error-message-style.md` gains the line on two-part messages
**And** the unit tests that pin copy are updated; `locale_parity` passes

#### Story 21.10: Epic 21 smoke test (Foundation Rule #7)

As the project,
I want one end-to-end journey from a blank browser over what the epic changed,
So that the epic is proven done.

**Covers:** Foundation Rule #7

**Acceptance Criteria:**

**Given** a blank browser with no injected cookie
**When** the test runs
**Then** it chains: `loginAs` → a series created by the spec, edited in a second tab, then saved from the first: the conflict shows above the form → a location created by the spec, edited with an empty name: the refusal shows under the field → its row on `/locations` reads the volume count in full → a title with a cover created by the spec, moved to the Trash and permanently deleted: its `/covers/<id>.jpg` answers 404 → a lowercase L-code scanned on `/catalog` activates the location
**And** it asserts only on its own rows (Rule #23); no `waitForTimeout`; green under `CI=true npx playwright test --workers=2`; if it fails, the epic is not done (`epic21-smoke.spec.ts`, its own `specIsbn` id)

#### Story 21.11: Documentation

As a reader of the manual,
I want it to match what v1.30.0 does,
So that I am not misled.

**Covers:** D15, documentation

**Acceptance Criteria:**

**Given** the user manual (English and French)
**Then** `12-operations-debugging.tex` says where the log level is set (D15), README and `.env.example` agree; the troubleshooting section on covers says the purge now removes cover files and drops the "cover downloaded during a backup" case; the forms and lowercase L-codes are described where the manual covers them
**And** every command the manual asks to copy that this epic touches is run once as written on the E2E stack (Rule #26)
**And** `CLAUDE.md` Key Patterns are updated (cover purge, lazy anonymous minting, `GIT_SHA`, `confirmModal`); the PDFs are rebuilt once
**And** release documentation (Rule #19, v1.30.0) is done at release time, not in this story

**Approved copy (EN / FR, project lead, 2026-12-05).** Field refusals are short; operation errors follow "what happened → why → what you can do". DE and IT are translated in the stories.

*21.2 Cover check*

| Key | EN | FR |
|---|---|---|
| `admin.covers.next_id_unreadable` | mybibli could not read the database’s next title number, so it cannot tell whether these %{count} files belong to this library. No repair is offered. Run the check again; if this persists, look at the application log. | mybibli n’a pas pu lire le prochain numéro de titre de la base : il ne peut donc pas savoir si ces %{count} fichiers appartiennent à cette bibliothèque. Aucune réparation n’est proposée. Relancez la vérification ; si le problème persiste, consultez le journal de l’application. |

*21.3 Forms*

| Key | EN | FR |
|---|---|---|
| `series.version_conflict` | Your changes were not saved: someone changed this series after you opened the form. The form now shows the latest version; make your change again. | Vos modifications n’ont pas été enregistrées : quelqu’un a modifié cette série après l’ouverture du formulaire. Le formulaire affiche maintenant la dernière version ; refaites votre modification. |
| `location.version_conflict` | Your changes were not saved: someone changed this location after you opened the form. The form now shows the latest version; make your change again. | Vos modifications n’ont pas été enregistrées : quelqu’un a modifié cet emplacement après l’ouverture du formulaire. Le formulaire affiche maintenant la dernière version ; refaites votre modification. |

Shown under their fields from now on, copy unchanged: `validation.required`, `location.invalid_node_type`, `location.cycle_detected`, `location.organizational_blocked_has_volumes`.

*21.4 Location tree*

| Key | EN | FR |
|---|---|---|
| `location.tree.volume_count_one` | %{count} volume | %{count} volume |
| `location.tree.volume_count_other` | %{count} volumes | %{count} volumes |

*21.9 Error messages*

| Key | EN | FR |
|---|---|---|
| `contributor.error.name_taken` | Nothing was saved: another contributor already has this name. Choose a different name, or use the existing contributor instead. | Rien n’a été enregistré : un autre contributeur porte déjà ce nom. Choisissez un autre nom, ou utilisez le contributeur existant. |
| `error.restore.gone` | This backup is no longer in the folder. Nothing was changed. Reload the list, then choose another backup. | Cette sauvegarde n’est plus dans le dossier. Rien n’a été modifié. Rechargez la liste, puis choisissez une autre sauvegarde. |
| `error.restore.not_a_backup` | This file cannot be restored: its name or its content is not that of a backup this version of mybibli can read. Nothing was changed. Choose another backup from the list. | Ce fichier ne peut pas être restauré : son nom ou son contenu n’est pas celui d’une sauvegarde que cette version de mybibli sait lire. Rien n’a été modifié. Choisissez une autre sauvegarde dans la liste. |
| `proposals.error_accept_kind` | This proposal cannot be accepted from this page. Nothing was changed; reload the page and try again. | Cette proposition ne peut pas être acceptée depuis cette page. Rien n’a été modifié ; rechargez la page et réessayez. |
| `proposals.edit_error_same_as_current` (D14) | This is already the title’s value; remove the line instead | C’est déjà la valeur du titre ; retirez plutôt la ligne |

*(Replaced 2026-12-05: the `edit_error_same_as_current` row above and the capitalisation of the other lower-case hints are dropped — see D14.)*

### Epic 22: P1 first, then the first outside requests

After v1.30.0 the tracker held four `priority:P1` issues (#517, #504, #722, #740) and two issues filed by an outside user, KoenR3, on 2026-12-22: a bug (#788, the default genre found by its French name), classed P1 by the project lead, and a change request (#789, a searchable series field on the title page, and creating a series from it). Rule #27: the P1 stories come first. Two small P3 issues (#773, #785) and a "drain the Lows" story (#710, #781) complete the epic.

**FRs:** none new
**NFRs:** none new
**UX-DRs:** none new
**Issues:** #517, #788, #740, #722, #504, #789, #773, #785, #710, #781

**Release.** v1.31.0 at the close of the epic, after its retrospective (announced to KoenR3 on #788 and #789).

**Scope (project lead, 2026-12-23).**
- In: every open P1 (#517, #504, #722, #740) and #788 (P1); #789, both parts; #773 and #785; drain the Lows: #710 (P2, the oldest P2 lot) and #781 (named for this epic by the epic 21 retrospective).
- Out: #492 (base path, answered), #591 (duplicate merge), #589, #655, #749, #681, #780, the other review-finding lots.

**What the issues did not say.**
- #788: an instance where the default genre was already renamed now holds two genres — the renamed one and a "Non classé" re-created by a scan. No migration can tell which one the library means.
- #788: today an *empty* default genre can be deleted (only the usage-count guard of story 8-4 stands in the way); the next scan then re-creates it silently.
- #788: the home page's uncategorized chip already reads `home.genre_filter.uncategorized` ("Uncategorized" / "Sans genre" / "Ohne Kategorie" / "Senza categoria"); the re-created genre's name is a separate key, so a library can tell the two apart.
- #789: the button of the title page's series form reads `series.assign` ("Add to series"); there is no "Assign" button.
- #789: `series.name` has no pinned collation; matching "asterix" with "Astérix" needs it pinned to `utf8mb4_unicode_ci` (like `labels.name`). There is no unique index on it, so the `ALTER` changes no constraint.
- #789: `SeriesService::create_series` already refuses a live namesake (`series.name_duplicate`); the dialog reuses it and the other series form refusals.
- #504: `MetadataResult` carries `authors: Vec<String>` only — no role. Keeping a translator or an illustrator *with its role* means a new field on `MetadataResult` and finding the role in `contributor_roles`, whose rows are renamable reference data seeded in French ("Traducteur", "Illustrateur") — the very defect #788 fixes for genres. See D9.
- #722: item 1 goes away only with the duplicate merge (#591), item 5 only with the MariaDB engine bump (on hold).

**Decisions (project lead, 2026-12-23, all approved as proposed).** (Rule #25 checklist: (a) no new file holds a secret; (b) clocks: no new time rule; (c) thresholds: the series search lists at most 15 names, from 2 characters, 300 ms after the last keystroke — no effect on the real library's data; (d) the "Make default" control's accessible name starts with its visible label; (e) `GET /series/search` names no record by id and answers Librarian+ only.)
- D1 (#517): `SearchService::enrich_title` propagates a lookup error (`AppError`) instead of a partial item; web search, API v1 and MCP `search_titles` answer their usual error. No new copy.
- D2 (#788): the default genre is identified by id, in the K/V setting `default_genre_id`. The migration records it only when exactly one live genre is named "Non classé" (positive shape, Rule #20); otherwise the setting stays absent and the first need creates the genre — named `genre.default_name` in the instance's default language — and records its id. A name is never matched again.
- D3 (#788): Admin → Reference data → Genres shows a "Default" badge on the default genre's row and a "Make default" action on every other live genre; it changes `default_genre_id` (optimistic lock on the setting row; a conflict reuses the existing settings conflict copy). No title changes genre: titles filed under the previous default stay there (no automatic move).
- D4 (#788): deleting the default genre is refused, even when it is empty (copy below). The home page hides the default genre's chip by id; `?filter=uncategorized` and the title edit form's empty genre read the setting and never create a row while the setting names a live genre. `DEFAULT_GENRE_NAME` goes.
- D5 (#740): a panic after a successful restore (the journal already removed) keeps maintenance on and shows the restart message (copy below), never the "restore the safety backup by hand" copy; a panic between the journal write and `mark_changed` removes the journal when it carries this `restore_id`; the restore POST takes an `Admission` in the bypass branch, dropped at the start of `restore_run`. The manual (story 22.11) gains the two operator notes of the issue.
- D6 (#722): items 2, 3, 4, 6, 7, 8, 9 are fixed or pinned by a test (story 22.4 lists which); items 1 (waits for #591) and 5 (waits for the engine bump) are accepted, named in the closing comment.
- D7 (#789 part 1): the title page's series `<select>` becomes a combobox (`role="combobox"`, listbox, keyboard: arrows, Enter, Escape, outside click closes) fed by `GET /series/search?q=` (Librarian+, JSON `[{id, name}]`, empty or > 255 characters → `[]`), at most 15 names, prefix matches first then contains, case and accents ignored, from 2 characters, 300 ms after the last keystroke. The combobox code moves from `static/js/contributor.js` into `static/js/autocomplete.js`, shared by both fields. Submitting with no series chosen shows the field hint under the field (copy below). The title page no longer loads every series (`SeriesModel::list_all_names` goes if it has no other reader). Omnibus and position prefill keep working.
- D8 (#789 part 2): when the text matches no live series, the listbox's last option is "Create series “…”". Choosing it opens the UX-DR8 modal (`#modal-slot`) with the series form fields (name pre-filled, type, total when closed, description); Confirm creates the series through `SeriesService::create_series` and, on success, closes the modal, fills the combobox with the new series and returns focus to the position field (Rule #21); a refusal shows under its field in the modal, typed values kept. `POST /series` keeps its redirect for the Series page; the title page posts to its own route. The series form shows on the title page even when the library has no series.
- D9 (#504, confirmed 2026-12-23): the first recommendation (keep relator-coded 700s *with their role*) needed a role field on `MetadataResult` and a lookup of `contributor_roles` by name, the #788 defect again. Approved instead for this epic: 245 $n / $p appended to the title in ISBD order (`. $n, $p`); 110/111 $a as authors when no 100 is present, then 710/711 $a; a 700 counts as an author only when it carries no relator (`$e` / `$4`) or an author relator (`$4 aut`, `$e author`, positive shape); every other 700 is dropped. Keeping the other contributors with their role becomes a change request (roles found by id, like genres after #788).
- D10 (#773): the cover `alt` is built from `cover.alt_text` in the request locale; the templates audit refuses a literal word next to an interpolation in a template `alt` / `aria-label` / `title` / `placeholder` value.
- D11 (#785): the manual (EN, FR) and `docs/dockerhub-overview.md` stop describing BDGest as a working source, the location label printing, and K10plus as a lookup (it completes zones); eight sources answer. No code change.
- D12 (#710): fixed: item 1 (a modal shows an error body only when it is exactly one `.feedback-entry`, the generic line otherwise), item 2 (`detail.error` on a modal Confirm is a failure: the modal stays open with the generic line), item 3 (the `t!()` calls listed take the request locale), item 4 (the generic line's dismiss name and fallback text from the locale bundle); item 5 and the two "also kept" notes are accepted, named in the closing comment. No new copy (existing generic and dismiss keys).
- D13 (#781): the three messages are rewritten (copy below); `location.organizational_blocked_has_volumes` becomes an `_one` / `_other` pair; the edit form's cycle refusal gets its own key, the move action keeps `location.cycle_detected`.
- D14: the copy below, in the four locales.

**Sequencing.** 22.1 (#517) first, alone. Then two lines: 22.2 (#788) → 22.6 (#789 part 1) → 22.7 (#789 part 2); 22.3 (#740) → 22.4 (#722) → 22.5 (#504). 22.8 and 22.9 on their own, after 22.5. Then 22.10 (epic smoke, Rule #7) → 22.11 (documentation) → retrospective → release v1.31.0.

**Couplings (Rule #24).**
- **Migrations**: 22.2 (`default_genre_id` setting) and 22.6 (`series.name` collation) each add one; 22.2's timestamp comes first. No test names "the newest migration" by hand (story 21-5).
- **`static/js/contributor.js`**: 22.6 moves its combobox into `autocomplete.js`; the contributor form's E2E specs are re-run in 22.6. 22.7 builds on 22.6's module.
- **`templates/pages/title_detail.html` / `src/routes/titles.rs`**: 22.2 touches the edit form's empty genre (`titles.rs`), 22.6 and 22.7 the series form; 22.8 the cover component. Different blocks; each rebases on the previous.
- **`src/templates_audit.rs`**: only 22.8.
- **`static/js/modal.js` / `mybibli.js`**: 22.7 uses the modal, 22.9 changes its error path (#710 items 1, 2); 22.9 runs after 22.7 and re-runs 22.7's E2E.
- **Restore and contributors**: 22.3 owns `src/services/backup/restore/` and `src/middleware/maintenance.rs`; 22.4 owns `models/contributor.rs`, the trash restore and the background author fetch. Disjoint.
- **`src/services/locations.rs`**: 22.9 (#710 item 3, #781). Only 22.9.
- **Locale files**: each story adds or rewords keys in its own blocks (22.2 `genre`, `admin.reference_data`; 22.3 `error.restore`; 22.6 / 22.7 `series`; 22.9 `location`, `feedback`). Run `cargo test --test integration locale_parity::` after each rebase.
- **E2E**: each story's cases go in new specs with their own `specIsbn` id and `VCODE_BLOCKS` entry. 22.2's spec renames the default genre — an instance-wide change other workers' scans see: it runs in its own Playwright project, chained after the others, and restores the name (like `admin-system-settings`).
- **Manual and PDFs**: 22.8 (#785 corrections) then 22.11 (epic documentation).
- **`sprint-status.yaml`**: the `epic-22` block is added by this planning PR (Rule #16); each story PR changes its own line plus `last_updated`.

**Stories:**

#### Story 22.1: Search lookups fail loudly (closes #517)

As a librarian or an agent,
I want a search that hits a lookup error to say so,
So that I never act on a partial result (no genre, no author, `volume_count: 0`).

**Covers:** D1

**Acceptance Criteria:**

**Given** `SearchService::enrich_title`
**Then** it returns `Result<_, AppError>` and every caller propagates it; no `unwrap_or_else(… default)` remains on the genre, primary contributor and volume count lookups
**And** the exact ISBN / V-code path answers the same error as the text path (web: the error entry; API v1: its error body; MCP: `ToolError::Internal`)
**And** a unit or DB test forces a lookup error and asserts the error, not a partial item; the existing search E2E specs stay green

#### Story 22.2: The default genre is found by its id (closes #788)

As the person running the library,
I want to rename the default genre into my library's language,
So that a scan never creates a second "Non classé" and the uncategorized filter stays true.

**Covers:** D2, D3, D4

**Acceptance Criteria:**

**Given** the migration
**When** exactly one live genre is named "Non classé"
**Then** `settings.default_genre_id` holds its id; otherwise no row is written
**And** `TitleService::find_default_genre_id` reads the setting; when it is absent or names a missing or trashed genre, it creates (or reactivates) a genre named `genre.default_name` in the default language, records its id, logs a `warn`, and never matches by name; the four callers (`create_from_isbn`, `create_from_code`, `?filter=uncategorized`, the edit form's empty genre) use it
**And** Admin → Reference data → Genres shows the badge on the default row and "Make default" on the others; using it changes the setting (version-guarded), re-renders the panel and says so (copy below); the badge moves, no title changes genre
**And** deleting the default genre is refused with the D4 message, even when empty
**And** the home page hides the default genre's chip by id; `DEFAULT_GENRE_NAME` and its pinning test are gone
**And** DB tests: rename then scan → no new genre, the title gets the renamed default; rename then `?filter=uncategorized` → no new row, its titles listed; setting naming a trashed genre → one genre created in the default language; migration with zero, one and two "Non classé" rows; delete refused
**And** an E2E spec in its own chained project renames the default genre, scans a new ISBN, reads the renamed genre on the title, uses "Make default" on another genre, tries to delete the default (refusal next to the row, Rule #3), and restores the original state

#### Story 22.3: Restore edge cases (closes #740)

As the person running the library,
I want a restore that worked to never tell me to undo it,
So that following the message never loses work.

**Covers:** D5

**Acceptance Criteria:**

**Given** `src/services/backup/restore/mod.rs` and `src/middleware/maintenance.rs`
**Then** `Progress` carries a `finished` flag; a panic after it keeps maintenance on and shows `error.restore.restart_needed` (copy below)
**And** a panic between the journal write and `mark_changed` removes the journal when it carries this `restore_id`
**And** the bypass branch of the restore POST takes an `Admission`, dropped at the start of `restore_run`
**And** unit tests inject a panic at each point and assert the outcome, the journal state and the maintenance state; `tests/backup_restore.rs` stays green

#### Story 22.4: Contributor races, the remaining items (closes #722)

As the maintainer,
I want the 19-3 review's deferred items fixed or pinned,
So that simultaneous credits and restores cannot link to a trashed contributor or lock more than they should.

**Covers:** D6, Rule #22

**Acceptance Criteria:**

**Given** the items of #722
**Then** item 2: the find-or-create fast path re-reads the contributor by primary key `LOCK IN SHARE MODE` and falls through to the insert when it is gone; item 3: the Trash restore's guarded `UPDATE` starts from the primary key (no range lock on `idx_*_deleted_at`), with a lock-scope test; item 4: the background author fetch truncates nothing and drops nothing silently — a name over 255 bytes is logged with its byte length and skipped as today, and a unit test pins it (or the limit is read in characters if the column allows it — the story decides from the schema); item 6: a lock-scope test covers the ODKU's next-key lock; item 7: the background fetch retries once on 1213; item 8: the acceptance treats a credit added meanwhile with the same role as already present; item 9: the backfill's cost is noted in the migration comment (no change: it ran once)
**And** items 1 and 5 are accepted, named in the issue's closing comment
**And** each fix has its DB test; no visible change, no E2E case

#### Story 22.5: Library of Congress MARC mapping (closes #504)

As a librarian cataloguing English-language books,
I want the LoC record's part titles and corporate authors kept, and translators not shown as authors,
So that the title and authors match the book.

**Covers:** D9

**Acceptance Criteria:**

**Given** `src/metadata/library_of_congress.rs::parse_marcxml_record`
**Then** 245 $n / $p are appended in ISBD order; 110/111 $a give the authors when no 100 is present, then 710/711 $a; a 700 is an author only with no relator or an author relator; every other 700 is dropped
**And** unit tests with MARCXML fixtures cover each case (part title, corporate main entry, meeting, translator `$4 trl`, illustrator `$e illustrator.`, author `$4 aut`, name-title `$t` still skipped)
**And** the mock metadata server serves one fixture for the E2E provider chain if the chain spec covers LoC; otherwise unit tests suffice (stated in the story)

#### Story 22.6: A searchable series field on the title page (#789 part 1)

As a librarian,
I want to find a series by typing part of its name,
So that adding a title to a series stays quick in a large library.

**Covers:** D7

**Acceptance Criteria:**

**Given** the title page
**Then** the series field is a combobox fed by `GET /series/search` (D7); `SeriesModel::search_by_name` uses `like_contains_pattern` and a new `like_prefix_pattern` in `src/utils.rs`; the migration pins `series.name` to `utf8mb4_unicode_ci`
**And** `static/js/autocomplete.js` holds the combobox; `contributor.js` uses it; the contributor E2E specs are green
**And** submitting with no series chosen shows `series.search_choose` under the field; omnibus and position prefill work as before
**And** the title page handler no longer calls `list_all_names`
**And** unit tests: `search_by_name` (contains, prefix first, trashed excluded, limit, `%` / `_` escaped, "asterix" finds "Astérix"); route tests: Anonymous refused, empty query `[]`; an E2E spec types part of a series name, chooses it with the keyboard, assigns, and reads the series on the title; another submits with no choice and reads the hint next to the field (Rule #3)

#### Story 22.7: Create a series from the title page (#789 part 2, closes #789)

As a librarian,
I want to create a missing series without leaving the title,
So that cataloguing the first tome of a new series is one flow.

**Covers:** D8, Rule #21

**Acceptance Criteria:**

**Given** the combobox of story 22.6
**When** the text matches no live series
**Then** the last option is "Create series “…”"; choosing it opens the modal with the name pre-filled; Confirm creates the series, closes the modal, selects it in the field and focuses the position field
**And** each series form refusal (name required, name taken, total required or invalid) shows under its field in the modal, typed values kept; the modal inherits the scanner guard
**And** the series form shows when the library has no series
**And** route tests cover success and each refusal; an E2E spec creates a series from a title page, assigns the title at a position and reads it on the series page; another submits a taken name and reads the refusal in the modal (Rule #3); a case where the position field held focus before opening the modal checks where focus returns

#### Story 22.8: Cover alt text in the reader's language, and the manual tells only the truth (closes #773, #785)

As a reader of mybibli or of its manual,
I want every cover described in my language and every documented feature to exist,
So that neither the page nor the manual misleads me.

**Covers:** D10, D11

**Acceptance Criteria:**

**Given** `templates/components/cover.html` and `src/templates_audit.rs`
**Then** the `alt` comes from `cover.alt_text` in the request locale; the audit refuses a literal word next to an interpolation in a template `alt` / `aria-label` / `title` / `placeholder`, with its own planted-case test; every hit is fixed or allow-listed with its reason
**And** the manual (EN, FR) and `docs/dockerhub-overview.md` are corrected per D11; the PDFs are rebuilt in 22.11
**And** an E2E case reads a cover's `alt` in English and in French

#### Story 22.9: Drain the Lows — modals and locations (closes #710, #781)

As a librarian,
I want modal errors that always make sense and location refusals that say what to do,
So that I am never left with raw proxy text or a dead end.

**Covers:** D12, D13, Rule #24 "drain the Lows"

**Acceptance Criteria:**

**Given** the items of #710 and #781
**Then** #710 items 1–4 are fixed per D12; item 5 and the "also kept" notes are accepted in the closing comment
**And** the #781 messages read as approved; the organisational refusal uses the `_one` / `_other` pair
**And** unit tests pin the locale of each `t!()` moved; an E2E case answers a modal Confirm with a non-entry 502 body (route intercept) and reads the generic line in the modal; another makes a location organisational while it holds one volume, then two, and reads each message next to the field (Rule #3); the 22.7 specs are re-run

#### Story 22.10: Epic 22 smoke test (Foundation Rule #7)

As the project,
I want one end-to-end journey from a blank browser over what the epic changed,
So that the epic is proven done.

**Covers:** Foundation Rule #7

**Acceptance Criteria:**

**Given** a blank browser with no injected cookie
**When** the test runs
**Then** it chains: `loginAs` → a title scanned by the spec → on its page, part of a missing series name typed in the series field → "Create series “…”" chosen, the series created in the modal → the title assigned at position 1 → the series page lists the title → the title page's cover reads its `alt` in the user's language
**And** it asserts only on its own rows (Rule #23); no `waitForTimeout`; green under `CI=true npx playwright test --workers=2`; if it fails, the epic is not done (`epic22-smoke.spec.ts`, its own `specIsbn` id)

#### Story 22.11: Documentation

As a reader of the manual,
I want it to match what v1.31.0 does,
So that I am not misled.

**Covers:** D5 (operator notes), documentation

**Acceptance Criteria:**

**Given** the user manual (English and French)
**Then** the reference-data chapter describes the default genre (badge, "Make default", deletion refused); the cataloguing chapter describes the series field and creating a series from a title; the restore section carries the two #740 operator notes
**And** every command the manual asks to copy that this epic touches is run once as written on the E2E stack (Rule #26)
**And** `CLAUDE.md` Key Patterns are updated (default genre by id, `autocomplete.js`, `/series/search`); the PDFs are rebuilt once
**And** release documentation (Rule #19, v1.31.0) is done at release time, not in this story

**Approved copy (four locales, project lead, 2026-12-23).** Field refusals are short; operation errors follow "what happened → why → what you can do". Key names are proposals; a story may move a key into its block's existing prefix, the text stays as approved.

*22.2 Default genre*

| Key | EN | FR | DE | IT |
|---|---|---|---|---|
| `genre.default_name` | Uncategorized | Non classé | Nicht zugeordnet | Non classificato |
| `admin.reference_data.genre_default_badge` | Default | Par défaut | Standard | Predefinito |
| `admin.reference_data.genre_make_default` | Make default | Définir par défaut | Als Standard festlegen | Imposta come predefinito |
| `admin.reference_data.genre_make_default_aria` | Make default: “%{name}” | Définir par défaut : « %{name} » | Als Standard festlegen: „%{name}“ | Imposta come predefinito: «%{name}» |
| `admin.reference_data.genre_made_default` | “%{name}” is now the default genre: titles created without a genre go there. Titles already filed keep their genre. | « %{name} » est maintenant le genre par défaut : les titres créés sans genre y sont rangés. Les titres déjà classés gardent leur genre. | „%{name}“ ist jetzt das Standardgenre: Titel, die ohne Genre angelegt werden, landen dort. Bereits eingeordnete Titel behalten ihr Genre. | «%{name}» è ora il genere predefinito: i titoli creati senza genere vi vengono inseriti. I titoli già classificati mantengono il loro genere. |
| `admin.reference_data.genre_default_delete_refused` | “%{name}” cannot be deleted: it is the default genre, given to titles created without one. Make another genre the default first, then delete this one. | « %{name} » ne peut pas être supprimé : c’est le genre par défaut, donné aux titres créés sans genre. Définissez d’abord un autre genre par défaut, puis supprimez celui-ci. | „%{name}“ kann nicht gelöscht werden: Es ist das Standardgenre, das Titeln ohne Genre zugewiesen wird. Legen Sie zuerst ein anderes Genre als Standard fest und löschen Sie dann dieses. | «%{name}» non può essere eliminato: è il genere predefinito, assegnato ai titoli creati senza genere. Imposta prima un altro genere come predefinito, poi elimina questo. |

*22.3 Restore*

| Key | EN | FR | DE | IT |
|---|---|---|---|---|
| `error.restore.restart_needed` | The backup was restored, but mybibli could not finish reloading its settings. Do not restore the safety backup: restart mybibli, then log in again. | La sauvegarde a été restaurée, mais mybibli n’a pas pu terminer le rechargement de ses réglages. Ne restaurez pas la sauvegarde de sécurité : redémarrez mybibli, puis reconnectez-vous. | Die Sicherung wurde wiederhergestellt, aber mybibli konnte seine Einstellungen nicht vollständig neu laden. Stellen Sie die Sicherheitssicherung nicht wieder her: Starten Sie mybibli neu und melden Sie sich dann erneut an. | Il backup è stato ripristinato, ma mybibli non è riuscito a ricaricare completamente le sue impostazioni. Non ripristinare il backup di sicurezza: riavvia mybibli, poi accedi di nuovo. |

*22.6 / 22.7 Series field*

| Key | EN | FR | DE | IT |
|---|---|---|---|---|
| `series.search_placeholder` | Type part of a series name | Tapez une partie du nom de la série | Teil eines Seriennamens eingeben | Digita una parte del nome della serie |
| `series.search_choose` | Choose a series from the list. | Choisissez une série dans la liste. | Wählen Sie eine Serie aus der Liste. | Scegli una serie dall’elenco. |
| `series.search_none` | No series matches “%{q}”. | Aucune série ne correspond à « %{q} ». | Keine Serie entspricht „%{q}“. | Nessuna serie corrisponde a «%{q}». |
| `series.search_count_one` | 1 series found | 1 série trouvée | 1 Serie gefunden | 1 serie trovata |
| `series.search_count_other` | %{count} series found | %{count} séries trouvées | %{count} Serien gefunden | %{count} serie trovate |
| `series.search_create` | Create series “%{name}” | Créer la série « %{name} » | Serie „%{name}“ anlegen | Crea la serie «%{name}» |
| `series.create_modal_title` | New series | Nouvelle série | Neue Serie | Nuova serie |
| `series.create_modal_confirm` | Create series | Créer la série | Serie anlegen | Crea la serie |
| `series.created_on_title` | Series “%{name}” created. Enter the position, then choose Add to series. | Série « %{name} » créée. Indiquez la position, puis choisissez Ajouter à une série. | Serie „%{name}“ angelegt. Geben Sie die Position ein und wählen Sie dann Zur Serie hinzufügen. | Serie «%{name}» creata. Inserisci la posizione, poi scegli Aggiungi alla serie. |

The last row names the button by its label in each locale (`series.assign`: “Add to series”, “Ajouter à une série”, “Zur Serie hinzufügen”, “Aggiungi alla serie”); DE says “Serie”, as the existing keys do. The modal's field refusals reuse the series form keys, unchanged.

*22.9 Locations (#781)*

| Key | EN | FR | DE | IT |
|---|---|---|---|---|
| `location.cycle_detected_parent` | This parent cannot be chosen: it is inside this location. Choose a parent outside it. | Ce parent ne peut pas être choisi : il se trouve à l’intérieur de cet emplacement. Choisissez un parent situé en dehors. | Dieser übergeordnete Ort kann nicht gewählt werden: Er liegt innerhalb dieses Standorts. Wählen Sie einen Ort außerhalb davon. | Questo livello superiore non può essere scelto: si trova all’interno di questa ubicazione. Scegli un livello esterno. |
| `location.organizational_blocked_has_volumes_one` | This location cannot become organizational: 1 volume is shelved here. Move it to another location first. | Cet emplacement ne peut pas devenir organisationnel : 1 volume y est rangé. Déplacez-le d’abord vers un autre emplacement. | Dieser Standort kann nicht organisatorisch werden: Hier steht 1 Exemplar. Stellen Sie es zuerst an einen anderen Standort. | Questa ubicazione non può diventare organizzativa: vi è collocato 1 esemplare. Spostalo prima in un’altra ubicazione. |
| `location.organizational_blocked_has_volumes_other` | This location cannot become organizational: %{count} volumes are shelved here. Move them to another location first. | Cet emplacement ne peut pas devenir organisationnel : %{count} volumes y sont rangés. Déplacez-les d’abord vers un autre emplacement. | Dieser Standort kann nicht organisatorisch werden: Hier stehen %{count} Exemplare. Stellen Sie sie zuerst an einen anderen Standort. | Questa ubicazione non può diventare organizzativa: vi sono collocati %{count} esemplari. Spostali prima in un’altra ubicazione. |
| `feedback.lcode_not_found` | No location has the label %{label}. Check the label, or create the location under Locations first. | Aucun emplacement ne porte l’étiquette %{label}. Vérifiez l’étiquette, ou créez d’abord l’emplacement sous Emplacements. | Kein Standort trägt das Etikett %{label}. Prüfen Sie das Etikett oder legen Sie den Standort zuerst unter Standorte an. | Nessuna ubicazione ha l’etichetta %{label}. Controlla l’etichetta, oppure crea prima l’ubicazione in Ubicazioni. |

DE and IT use the words of the existing locale files: “Standort(e)”, “Exemplar(e)”; “Ubicazione / Ubicazioni”, “esemplare(i)”.

### Epic 23: A tidy catalogue, in your language

After v1.31.2 no P1 or P2 issue is open. The project lead asked on 2026-12-26 for the remaining language issues together with new features: merging duplicates (#591) and an agent that corrects more (#589). Three P3 issues about lost or unclear error messages complete the epic.

**FRs:** none new
**NFRs:** none new
**UX-DRs:** none new
**Issues:** #591, #589, #818, #800, #819, #796, #802, #805

**Release.** v1.32.0 at the close of the epic, after its retrospective.

**Scope (project lead, 2026-12-26).**
- In: the issues above, and the BnF responsibility statement stored as an author name (found while planning).
- Out: #492 (waiting for FrnchFrgg's answer), #655 (shelving rules to set first), #749 (depends on the database engine question), the sqlx 0.9 upgrade (after this epic).

**What the issues did not say.**
- #591: the duplicates it lists date from 2026-11-03; the list is read again before the agent story (23.11).
- #591: a merged contributor's name comes back with the next scan, since sources keep sending it. See D4.
- #591: `metadata/bnf.rs` falls back on 200 $f (the statement of responsibility) when a record has no 700: "Isaac Asimov ; traduit de l'anglais" becomes a contributor's name. The origin of the trailing comma ("Seron,") is not established; `marc::trim_isbd_punctuation` already strips it where it is used. 23.1 finds it or says it could not.
- #591: accepting a proposal is open to librarians today; a merge is for administrators. See D7.
- #800: `AppError` carries no locale, and `error.version_mismatch` / `error.soft_deleted` insert a technical English name ("Ce volume_state…"), with a gender French, German and Italian cannot agree.
- #800: the audit of 2026-12-26 finds 64 `t!()` calls without `locale =` in production code (plus three matches inside the audit's own code).
- #819: scans find the default genre and the author role by an internal mark (`default_genre_id`, `is_primary`), never by name: renaming the seeded rows breaks nothing.
- #589: `metadata_proposals.rs` (1 565 lines) and `proposal_edit.rs` (1 818) are close to the 2 000-line limit (Rule #12): the new lines go in new modules.

**Decisions approved (project lead, 2026-12-26).**
- D1 (#591): a merge is **final**, no undo. The absorbed record goes to the Trash, empty. **The manual recommends a backup before merging**, and the confirmation says so.
- D2 (#591, changed the same day at the project lead's suggestion): the two records are shown side by side and, for each field that differs, the administrator **chooses which value is kept**. Preselected: the kept record's value, or the duplicate's when the kept one is empty — confirming without touching anything loses no value the kept record had.
- D3 (#591): merging is for **administrators**.
- D4 (#591): the merged contributor's name is remembered and credited to the kept contributor (checkbox, ticked by default).
- D5 (#591): two titles with **different ISBNs** are never merged: they are different editions. Equal ISBNs, or one missing, are accepted.
- D6 (#591): the agent may propose merges, in the last feature story.
- D7 (#591): librarians see a merge proposal; only an administrator accepts or rejects it.
- D8: the BnF responsibility statement is no longer taken as it is for an author name.
- D9 (#589): three stories — fields, clearing, contributors.
- D10 (#819): the setup wizard names the starting data in the chosen language, on a new database only, for unused rows that still have their original name. An existing library does not change.

**Decisions approved with this plan (project lead, 2026-12-26).** (Rule #25 checklist: (a) no file holds a secret; (b) no new time rule; (c) no threshold; the remembered names touch only future credits; (d) accessible names start with the visible label; (e) the merge pages and searches answer administrators only.)
- D11 (#591, titles): what follows the kept title: every volume with its loans, labels and location; the absorbed title's labels; its series places **in series the kept title is not in**; expected tomes it settled. Contributors and the cover are choices of D2 like any field; contributors are chosen as a whole list (one title's, the other's, or both).
- D12 (#591, titles): also refused: two different ISSNs or UPCs, and two media types that are not both printed (a book and its film may share a name). A book and a comic may be merged: many comics are filed as books.
- D13 (#591): pending proposals on the absorbed record become outdated; those on the kept record follow the usual rules.
- D14 (#591, contributors): a remembered name serves **sources and the agent** only. Typed by hand, it creates a contributor as today: this is the way out for a namesake. The kept contributor's page lists the remembered names, and an administrator can remove one.
- D15 (#589): new proposable fields: media type, genre (one of the library's), language, ISBN, page count. The agent may clear subtitle, description, publisher, publication year, Dewey code and page count — never title, media type, genre, language or ISBN.
- D16 (#589): the agent may propose to remove a contributor from a title or to change the role. The contributor's own record stays.
- D17 (#800, #818): one neutral text replaces the two messages that inserted a technical name (copy below). The locale reaches `AppError` through the request, not through each call. `APP_LANGUAGE` stops being read: the default language of Admin → System serves everywhere; the variable is ignored, never refused.
- D18 (#796): when the session has expired, a search field says so under itself, with a link to log in again and come back to the page.
- D19: the copy below, in the four locales.
- D20 (#591, follows from D2): a value chosen on the merge page is a decision by hand: the field is marked hand-edited and no later download overwrites it. For contributors, the name and the biography are chosen; the name not chosen is the one remembered (D4). A field equal on both sides is shown without a choice.

**Sequencing.** 23.1 → 23.2 → 23.3 (languages and sources first: later stories add texts under the new audit). Then two lines: 23.4 → 23.5 → 23.6 (merges) and 23.7 → 23.8 → 23.9 (agent). 23.10 (error messages) on its own after 23.2. 23.11 (merge proposals) after both lines. Then 23.12 (smoke) → 23.13 (documentation) → retrospective → release v1.32.0.

**Couplings (Rule #24).**
- **Migrations**: only 23.4 (`contributor_aliases`) and 23.11 (proposal kind).
- **`ContributorModel::find_or_create_in`**: 23.4 changes it; 23.9 calls it. 23.9 rebases on 23.4.
- **`error/mod.rs`, the `t!()` calls**: only 23.2; it touches many files, so it is merged before the two lines start.
- **`static/js/autocomplete.js`**: 23.4 and 23.5 use it, 23.10 changes its failure path; whichever comes second re-runs the other's E2E.
- **`static/js/modal.js`**: only 23.10.
- **Setup wizard E2E**: only 23.3 (its own CI lane).
- **Locale files**: each story its own blocks; `locale_parity::` after each rebase.
- **`sprint-status.yaml`**: the `epic-23` block comes with this planning PR (Rule #16).

**Stories:**

#### Story 23.1: Sources give a clean author name (D8)

As a librarian,
I want a scan to credit a person, not a sentence,
So that merged duplicates do not come back.

**Acceptance Criteria:**

**Given** a BnF record without a 700 field
**When** its 200 $f is one plain name ("Author Name")
**Then** the name is credited as today
**And** of a statement with several parts, only the first is read, and only when it is one plain name: "Isaac Asimov ; traduit de l'anglais" gives "Isaac Asimov"; a list of names, brackets, or an opening such as "par" or "sous la direction de" gives no author (positive shape, Rule #20)
**And** the source of "Seron," is looked for in every provider's sample; found, it is fixed with a test; not found, the story says so
**And** contributors already stored are not rewritten: they are merged by hand (23.4)

#### Story 23.2: Every text in the reader's language (closes #818, #800)

As a reader,
I want no message in another language than mine,
So that I understand every page.

**Acceptance Criteria:**

**Given** the sites listed by #818 and #800 and the 64 `t!()` calls without `locale`
**Then** each text is shown in the reader's language, in the four locales, existing keys reused where the word already exists
**And** `AppError` answers in the request's language, including the internal error, and no technical name ("volume_state", "Item not found in trash") reaches the page
**And** the audit refuses a `t!()` without `locale`, and a literal word in a template's text (short allow-list: mybibli, ISBN, ISSN, UPC, key names, language codes)
**And** `wishlist_print.html` declares its language; the MCP server keeps its English messages
**And** an E2E case in German reads a volume's page, a contributor refusal and an inline edit form

#### Story 23.3: Starting data in the chosen language (closes #819)

As someone installing mybibli,
I want genres, conditions, roles and location types in my language,
So that I do not rename them one by one.

**Acceptance Criteria:**

**Given** a new database whose wizard is being completed
**When** the last step is confirmed
**Then** each seeded row that still has its original name and is used by nothing takes its name in the chosen language (table below)
**And** a row renamed, used, deleted, or whose new name is already taken is left alone, and the wizard still completes
**And** an instance whose wizard is finished, or is skipped by `MYBIBLI_SKIP_SETUP`, never changes
**And** the default genre and the author role still work after the renaming (a scan test in German)

#### Story 23.4: Merge two contributors (#591)

As an administrator,
I want to merge "Seron," into "Pierre Seron",
So that one person has one entry.

**Acceptance Criteria:**

**Given** the page of the contributor to keep, seen by an administrator
**When** "Merge a duplicate" is chosen and the duplicate picked in the search field
**Then** a page shows both records side by side with their numbers of titles, and a choice for the name and for the biography when they differ (D2, D20)
**And** the confirmation (UX-DR8) says it is final and recommends a backup
**And** on confirmation, in one transaction, the credits move (a credit the kept contributor already has in the same role is not doubled), the chosen name and biography are written, the duplicate goes to the Trash, the name not chosen is remembered when the box is ticked, and one `admin_audit` row is written
**And** names remembered for the duplicate move to the kept contributor
**And** a librarian sees neither the action nor the page (403)
**And** both rows are locked by primary key in id order; the story lists the interleavings first (Rule #22): a scan crediting the duplicate, a rename, a deletion, two opposite merges

#### Story 23.5: Merge two titles — comparison and rules (#591)

As an administrator,
I want to compare two records of the same book before merging,
So that I keep the right one.

**Acceptance Criteria:**

**Given** a title's page, seen by an administrator
**When** "Merge a duplicate" is chosen and the other title found by name, ISBN or #number
**Then** a page shows both records side by side, field by field, with a choice (radio buttons, keyboard and screen reader) on each field that differs, preselected as D2 says, and lists the volumes, loans, series places and labels that will move
**And** a refused pair (D5, D12) shows the reason and no merge button
**And** nothing is written by this story: the button comes with 23.6, and both are released together

#### Story 23.6: Merge two titles — the merge (closes the web part of #591)

As an administrator,
I want the merge to move everything that belongs to the duplicate,
So that no volume or loan is lost.

**Acceptance Criteria:**

**Given** the comparison page of an accepted pair
**When** the merge is confirmed
**Then** the chosen values (D2, D20) and D11 apply in one transaction, the duplicate goes to the Trash without a volume, its retry-queue row is closed, its pending proposals become outdated, and one `admin_audit` row is written
**And** an active loan stays active, on the same volume, for the same borrower
**And** the refusal rules are checked again under the locks; a record changed since the page was shown is refused, nothing written
**And** a posted choice naming an unknown field or side is refused; a chosen value is the one stored, read under the locks, never a value sent by the form; the cover file is copied after the commit, and a failed copy is reported
**And** the interleavings are listed first, one test each (Rule #22): a volume added to the duplicate, a loan or return, a background fetch finishing, a proposal accepted, a title deletion, two opposite merges
**And** the merge is run on a copy of realistic data before review, and its result read

#### Story 23.7: The agent proposes more fields (#589 part 1)

As a librarian,
I want the agent to propose the media type, genre, language, ISBN and page count,
So that I only have to approve.

**Acceptance Criteria:**

**Given** `propose_title_metadata`
**Then** the five fields of D15 are accepted, checked by the rules of the edit form (one ISBN rule, `metadata::language`, a live genre by its exact name, stored by id)
**And** an ISBN another title holds is refused at filing and at acceptance
**And** staleness and rejection stay per field (story 12-2), and an accepted field is marked hand-edited
**And** an accepted ISBN or media type carries the new identity into the title's other pending proposals
**And** the review and line-edit screens show the genre's and the language's name

#### Story 23.8: The agent proposes to clear a field (#589 part 2)

As a librarian,
I want the agent to propose emptying a wrong subtitle,
So that wrong data can leave the catalogue.

**Acceptance Criteria:**

**Given** `propose_title_metadata` with a separate list of fields to clear (never an implicit `null`)
**Then** only the clearable fields of D15 are accepted, a field already empty is refused, and a field cannot be both set and cleared
**And** the review shows "will be emptied" with the value that goes
**And** once accepted, the field is marked hand-edited: no source fills it again

#### Story 23.9: The agent corrects contributors (#589 part 3, closes #589)

As a librarian,
I want the agent to propose removing a contributor or correcting a role,
So that Uderzo is credited as illustrator.

**Acceptance Criteria:**

**Given** the title's credits as `get_title` gives them, with their ids
**Then** the agent may propose to remove a credit or change its role, together with additions
**And** a credit changed or removed since the filing outdates the proposal
**And** a role the contributor already has on the title merges the two credits, never an error
**And** after acceptance a new metadata download does not bring the removed credit back

#### Story 23.10: No error without a word (closes #796, #802, #805)

As a librarian,
I want to be told when the session or the connection is lost,
So that I do not retry blindly.

**Acceptance Criteria:**

**Given** an expired session
**When** a search field (series, contributor, borrower) is used
**Then** the message of D18 shows under the field, and its link comes back to the page after login, never to a JSON address
**And** a request without any answer shows the "no connection" text instead of "Server error (0)"
**And** an error answering a Confirm whose modal was closed meanwhile shows in the page's message list, once; the modal flag is reset when the request ends
**And** each case has its E2E test

#### Story 23.11: The agent proposes merges (closes #591)

As an administrator,
I want the agent to point out duplicates as merge proposals,
So that I only check and confirm.

**Acceptance Criteria:**

**Given** two MCP propose tools, one for contributors and one for titles, naming the record to keep and the duplicate
**Then** filing refuses the pairs the web refuses; one pending merge per pair, in either direction
**And** the review shows the comparison of 23.4 / 23.5, where the administrator makes the choices before accepting (the agent names the pair only); a librarian sees it with the D7 line and no button; the server refuses a librarian's accept, reject or edit
**And** acceptance runs the very code of 23.4 / 23.6; a record changed since the filing outdates the proposal
**And** a rejection blocks the pair in both directions for the usual delay
**And** the threat model and the registry tests know the two tools

#### Story 23.12: Epic 23 smoke test (Foundation Rule #7)

**Given** a blank browser with no injected cookie
**When** the test runs
**Then** it chains: `loginAs` → two titles created by the spec, the second with a volume → merged from the first one's page → the volume listed on the kept title → two contributors merged → the kept one's page lists the remembered name → the interface switched to German, the volume's page read in German
**And** it asserts only on its own rows (Rule #23), green under `CI=true npx playwright test --workers=2`

#### Story 23.13: Documentation

**Given** the user manual (English and French)
**Then** a section describes merging: who, what moves, what is refused, that it is final, and **the recommended backup before merging** (D1), with the way to make one
**And** the assistant chapter lists the new proposals (its sentence saying that a proposal never empties a value and only adds contributors is now false, and `docs/route-role-matrix.md` too); the installation chapter describes the starting data and drops `APP_LANGUAGE`
**And** `CLAUDE.md`, the threat model and the PDFs are updated; the release documents (Rule #19) come with the release

#### Story 23.14: Security fixes before v1.32.0

Added on 2026-12-27: the project lead asked for a full security review before the release; its findings are fixed here. Criteria and decisions: the story file. What is left for v1.33.0 is in GitHub issues, in general terms.

**Approved copy (four locales, project lead, 2026-12-26, the three keys added with D2's change included).** Key names are proposals. Words already present in the locale files (Label, Condition, Edition, Location, Edit, Save, Cancel, Dismiss, "Something went wrong on our end…") are reused as they are.

*23.2 Language*

| Key | EN | FR | DE | IT |
|---|---|---|---|---|
| `error.record_changed` | Someone else just changed this record. Reload the page to see the latest version, then try again. | Quelqu’un d’autre vient de modifier cette fiche. Rechargez la page pour voir la dernière version, puis réessayez. | Jemand anderes hat diesen Eintrag gerade geändert. Laden Sie die Seite neu, um die aktuelle Fassung zu sehen, und versuchen Sie es erneut. | Qualcun altro ha appena modificato questa scheda. Ricarica la pagina per vedere l’ultima versione, poi riprova. |
| `error.record_deleted` | This record was just deleted. Reload the page to refresh the list. | Cette fiche vient d’être supprimée. Rechargez la page pour actualiser la liste. | Dieser Eintrag wurde soeben gelöscht. Laden Sie die Seite neu, um die Liste zu aktualisieren. | Questa scheda è stata appena eliminata. Ricarica la pagina per aggiornare l’elenco. |
| `metadata.no_code` | This title has no ISBN, ISSN or UPC to search with. Add one to the title, then try again. | Ce titre n’a ni ISBN, ni ISSN, ni UPC pour lancer la recherche. Ajoutez-en un au titre, puis réessayez. | Dieser Titel hat keine ISBN, ISSN oder UPC für die Suche. Ergänzen Sie eine beim Titel und versuchen Sie es erneut. | Questo titolo non ha ISBN, ISSN o UPC con cui cercare. Aggiungine uno al titolo, poi riprova. |
| `metadata.col_accept` | Accept? | Accepter ? | Übernehmen? | Accettare? |
| `volume.back` | Back | Retour | Zurück | Indietro |
| `volume.edition_placeholder` | paperback, hardcover, collector’s edition… | poche, relié, collector… | Taschenbuch, gebunden, Sammlerausgabe… | tascabile, rilegato, da collezione… |
| `location.on_loan` | On loan | En prêt | Ausgeliehen | In prestito |
| `location.shelved` | Shelved | En rayon | Im Regal | Sullo scaffale |
| `admin.trash.restore_conflict_contributor` | This contributor’s role in “%{title}” was changed or removed. | Le rôle de ce contributeur dans « %{title} » a été modifié ou retiré. | Die Rolle dieses Mitwirkenden bei „%{title}“ wurde geändert oder entfernt. | Il ruolo di questo collaboratore in «%{title}» è stato modificato o rimosso. |
| `nav.main_label` | Main navigation | Navigation principale | Hauptnavigation | Navigazione principale |
| `nav.home_label` | mybibli — home | mybibli — accueil | mybibli — Startseite | mybibli — pagina iniziale |

*23.4 Contributors*

| Key | EN | FR | DE | IT |
|---|---|---|---|---|
| `merge.action` | Merge a duplicate | Fusionner un doublon | Dublette zusammenführen | Unisci un duplicato |
| `merge.contributor_search` | Type part of the duplicate’s name | Tapez une partie du nom du doublon | Teil des Namens der Dublette eingeben | Digita una parte del nome del duplicato |
| `merge.contributor_choose` | Choose a contributor from the list. | Choisissez un contributeur dans la liste. | Wählen Sie einen Mitwirkenden aus der Liste. | Scegli un collaboratore dall’elenco. |
| `merge.kept` | Kept | Conservée | Bleibt erhalten | Conservata |
| `merge.absorbed` | Duplicate, moved to the Trash | Doublon, mis à la corbeille | Dublette, kommt in den Papierkorb | Duplicato, spostato nel cestino |
| `merge.choose_values` | For each field that differs, choose the value to keep. | Pour chaque champ différent, choisissez la valeur à garder. | Wählen Sie für jedes abweichende Feld den Wert, der erhalten bleibt. | Per ogni campo diverso, scegli il valore da conservare. |
| `merge.empty_value` | (empty) | (vide) | (leer) | (vuoto) |
| `merge.remember_name` | Remember “%{name}”: next time a source gives this name, credit “%{kept}” | Retenir « %{name} » : quand une source donnera ce nom, créditer « %{kept} » | „%{name}“ merken: Nennt eine Quelle diesen Namen, wird „%{kept}“ eingetragen | Ricorda «%{name}»: quando una fonte darà questo nome, accreditare «%{kept}» |
| `merge.remember_help` | Untick it when another person may have the same name. | Décochez si une autre personne peut porter ce nom. | Deaktivieren, wenn eine andere Person so heißen könnte. | Deseleziona se un’altra persona può avere questo nome. |
| `merge.modal_title` | Merge “%{name}” into “%{kept}”? | Fusionner « %{name} » dans « %{kept} » ? | „%{name}“ mit „%{kept}“ zusammenführen? | Unire «%{name}» a «%{kept}»? |
| `merge.modal_body` | This cannot be undone. Make a backup first: Admin → Backups. | Cette action est définitive. Faites d’abord une sauvegarde : Admin → Sauvegardes. | Dies kann nicht rückgängig gemacht werden. Erstellen Sie zuerst eine Sicherung: Verwaltung → Sicherungen. | Questa azione è definitiva. Fai prima un backup: Amministrazione → Backup. |
| `merge.confirm` | Merge | Fusionner | Zusammenführen | Unisci |
| `merge.done` | “%{name}” was merged into “%{kept}”. | « %{name} » a été fusionné dans « %{kept} ». | „%{name}“ wurde mit „%{kept}“ zusammengeführt. | «%{name}» è stato unito a «%{kept}». |
| `merge.changed` | Nothing was merged: one of the two records changed in the meantime. Reload the page, check them, then try again. | Rien n’a été fusionné : l’une des deux fiches a changé entre-temps. Rechargez la page, vérifiez-les, puis réessayez. | Es wurde nichts zusammengeführt: Einer der beiden Einträge hat sich inzwischen geändert. Laden Sie die Seite neu, prüfen Sie beide und versuchen Sie es erneut. | Non è stato unito nulla: una delle due schede è cambiata nel frattempo. Ricarica la pagina, controllale, poi riprova. |
| `contributor.remembered_names` | Names also credited to this contributor | Noms aussi attribués à ce contributeur | Namen, die ebenfalls diesem Mitwirkenden zugeordnet werden | Nomi attribuiti anche a questo collaboratore |
| `contributor.forget_name` | Forget “%{name}” | Oublier « %{name} » | „%{name}“ vergessen | Dimentica «%{name}» |

*23.5 / 23.6 Titles*

| Key | EN | FR | DE | IT |
|---|---|---|---|---|
| `merge.title_search` | Title, ISBN or #number of the duplicate | Titre, ISBN ou #numéro du doublon | Titel, ISBN oder #Nummer der Dublette | Titolo, ISBN o #numero del duplicato |
| `merge.title_choose` | Choose a title from the list. | Choisissez un titre dans la liste. | Wählen Sie einen Titel aus der Liste. | Scegli un titolo dall’elenco. |
| `merge.contributors_both` | Keep both lists | Garder les deux listes | Beide Listen behalten | Conserva entrambi gli elenchi |
| `merge.will_move` | Moved to the kept title | Déplacé vers le titre conservé | Wird zum behaltenen Titel verschoben | Spostato al titolo conservato |
| `merge.refused_code` | These titles cannot be merged: their %{code} differ, so they are different editions. | Ces titres ne peuvent pas être fusionnés : leurs %{code} diffèrent, ce sont donc des éditions différentes. | Diese Titel können nicht zusammengeführt werden: %{code} ist verschieden, es sind also verschiedene Ausgaben. | Questi titoli non possono essere uniti: %{code} è diverso, quindi sono edizioni diverse. |
| `merge.refused_media` | These titles cannot be merged: one is “%{a}”, the other “%{b}”. If one is filed under the wrong media type, correct it first. | Ces titres ne peuvent pas être fusionnés : l’un est « %{a} », l’autre « %{b} ». Si l’un d’eux a un mauvais type de média, corrigez-le d’abord. | Diese Titel können nicht zusammengeführt werden: Einer ist „%{a}“, der andere „%{b}“. Ist ein Medientyp falsch, korrigieren Sie ihn zuerst. | Questi titoli non possono essere uniti: uno è «%{a}», l’altro «%{b}». Se uno ha il tipo di supporto sbagliato, correggilo prima. |
| `merge.cover_failed` | The titles were merged, but the duplicate’s cover could not be copied. Add the cover on the title’s page. | Les titres ont été fusionnés, mais la couverture du doublon n’a pas pu être copiée. Ajoutez-la depuis la page du titre. | Die Titel wurden zusammengeführt, aber das Cover der Dublette konnte nicht kopiert werden. Fügen Sie es auf der Seite des Titels hinzu. | I titoli sono stati uniti, ma la copertina del duplicato non è stata copiata. Aggiungila dalla pagina del titolo. |

*23.8 / 23.9 / 23.11 Proposals*

| Key | EN | FR | DE | IT |
|---|---|---|---|---|
| `proposals.will_clear` | will be emptied | sera vidé | wird geleert | sarà svuotato |
| `proposals.contributor_remove` | Remove %{name} (%{role}) | Retirer %{name} (%{role}) | %{name} (%{role}) entfernen | Rimuovi %{name} (%{role}) |
| `proposals.contributor_role` | %{name}: %{old} → %{new} | %{name} : %{old} → %{new} | %{name}: %{old} → %{new} | %{name}: %{old} → %{new} |
| `proposals.kind_merge` | Duplicate to merge | Doublon à fusionner | Dublette zum Zusammenführen | Duplicato da unire |
| `proposals.merge_admin_only` | A merge is final: only an administrator can accept or reject this proposal. | Une fusion est définitive : seul un administrateur peut accepter ou refuser cette proposition. | Eine Zusammenführung ist endgültig: Nur ein Administrator kann diesen Vorschlag annehmen oder ablehnen. | Un’unione è definitiva: solo un amministratore può accettare o rifiutare questa proposta. |

*23.10 Error messages*

| Key | EN | FR | DE | IT |
|---|---|---|---|---|
| `error.no_answer` | mybibli did not answer. Check your connection, reload the page to see whether the change was saved, then try again. | mybibli n’a pas répondu. Vérifiez votre connexion, rechargez la page pour voir si la modification a été enregistrée, puis réessayez. | mybibli hat nicht geantwortet. Prüfen Sie Ihre Verbindung, laden Sie die Seite neu, um zu sehen, ob die Änderung gespeichert wurde, und versuchen Sie es erneut. | mybibli non ha risposto. Controlla la connessione, ricarica la pagina per vedere se la modifica è stata salvata, poi riprova. |
| `error.search_session_expired` | Your session has expired, so the search cannot run. | Votre session a expiré : la recherche ne peut pas aboutir. | Ihre Sitzung ist abgelaufen, die Suche ist daher nicht möglich. | La tua sessione è scaduta: la ricerca non è possibile. |
| `error.log_in_again` | Log in again | Se reconnecter | Erneut anmelden | Accedi di nuovo |

*23.3 Starting data* (current name first; names already in the target language do not change)

| Kind | Now | EN | FR | DE | IT |
|---|---|---|---|---|---|
| Genre | Roman | Novel | Roman | Roman | Romanzo |
| Genre | BD | Comics | BD | Comic | Fumetti |
| Genre | Science-Fiction | Science fiction | Science-Fiction | Science-Fiction | Fantascienza |
| Genre | Policier | Crime | Policier | Krimi | Giallo |
| Genre | Jeunesse | Children’s | Jeunesse | Kinder und Jugend | Ragazzi |
| Genre | Musique | Music | Musique | Musik | Musica |
| Genre | Film | Film | Film | Film | Film |
| Genre | Documentaire | Non-fiction | Documentaire | Sachbuch | Saggistica |
| Genre | Revue | Magazine | Revue | Zeitschrift | Rivista |
| Genre | Rapport | Report | Rapport | Bericht | Rapporto |
| Genre | Non classé | Uncategorized | Non classé | Nicht zugeordnet | Non classificato |
| Condition | Neuf | New | Neuf | Neu | Nuovo |
| Condition | Bon | Good | Bon | Gut | Buono |
| Condition | Usé | Worn | Usé | Abgenutzt | Usurato |
| Condition | Endommagé | Damaged | Endommagé | Beschädigt | Danneggiato |
| Role | Auteur | Author | Auteur | Autor | Autore |
| Role | Illustrateur | Illustrator | Illustrateur | Illustrator | Illustratore |
| Role | Traducteur | Translator | Traducteur | Übersetzer | Traduttore |
| Role | Réalisateur | Director | Réalisateur | Regisseur | Regista |
| Role | Compositeur | Composer | Compositeur | Komponist | Compositore |
| Role | Interprète | Performer | Interprète | Interpret | Interprete |
| Role | Scénariste | Scriptwriter | Scénariste | Szenarist | Sceneggiatore |
| Role | Coloriste | Colorist | Coloriste | Kolorist | Colorista |
| Location type | Room | Room | Pièce | Raum | Stanza |
| Location type | Furniture | Furniture | Meuble | Möbel | Mobile |
| Location type | Shelf | Shelf | Étagère | Regalboden | Ripiano |
| Location type | Box | Box | Boîte | Kiste | Scatola |
