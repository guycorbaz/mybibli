# Story 23.14: Security fixes before v1.32.0

Status: done

## Story

As the person who runs mybibli at home,
I want the findings of the internal security review fixed before v1.32.0,
so that the library, its accounts and its keys stay mine.

Origin: internal security review of 2026-12. The repository is public: this file says what changes, not how a weakness could be used.

## Acceptance criteria

1. The published compose file does not publish the database, and refuses to start without the two passwords.
2. A cover is downloaded from public addresses only.
3. A new password ends the sessions opened with the old one.
4. No provider key, session token or password hash reaches the log.
5. mybibli does not start when the seeded accounts cannot be removed.
6. A source's answer is read up to 5 MiB, no more.

## Design

- **Database (`docker-compose.yml`, `.env.example`, README, manual chapter 1).** No `ports:` on `db`; `MYSQL_PASSWORD` and `MYSQL_ROOT_PASSWORD` required, empty in `.env.example`. `MYSQL_PORT` is the port mybibli connects to, no longer a published one. The manual said that `DATABASE_URL` of `.env` had to agree with the parts, and that the `MYSQL_*` values were unused with an external database: the compose file builds the URL from the parts in both cases, so both passages are corrected.
- **Covers (`services/cover_client.rs`).** One client type, `CoverClient`, required by every cover download and probe: http/https, no credentials, public addresses only, checked where the connection is made (DNS resolver) and on each redirect (5 at most), no proxy. A refusal is a failed download, as before for the user, and a `warn` with scheme, host and path. `MYBIBLI_ALLOW_PRIVATE_COVER_HOSTS` (off by default, read at startup) lifts the address check for the E2E stack.
- **Sessions (`models/user.rs`, `models/session.rs`).** `UserModel::update` runs in one transaction and ends the user's sessions when it writes a new hash, except the acting administrator's current one. One function ends sessions for a password change, a deactivation and `MYBIBLI_RESET_ADMIN`.
- **Sources (`metadata/http.rs`).** `error_text` removes the address from a request error; `read_json` / `read_text` read under the cap, whatever size is announced. Cover downloads share the capped reader with their own 10 MiB.
- **Log (`middleware/auth.rs`).** The token field is gone. The other log lines were searched for tokens, hashes and keys: the only one left is the one-time password of `MYBIBLI_RESET_ADMIN`, on purpose (threat model § 5.7).
- **Restore (`backup/restore/load.rs`).** The dump's statements hold the library's values: they run on a connection of their own with statement logging off, and an error gives the server's number and SQLSTATE, not its text, which quotes values. The dump side only sends `SELECT`s without values.
- **Start-up (`services/startup.rs`, `main.rs`).** `prepare_database` returns an error when the seed gate fails; the process exits with code 1. A restore goes through the same function: there, the failure puts the safety backup back.

## Interleavings (Rule #22)

Lock order: user row, then sessions by primary key.

| # | Meanwhile | Expected | Test |
|---|---|---|---|
| I1 | A sign-in checked the old password before the change is committed | It waits for the change, then is refused; no session | `a_sign_in_with_the_old_password_does_not_outlive_the_change` |
| I2 | A sign-in was committed before the change | Its session ends with the others | `a_new_password_ends_the_other_sessions_of_that_user` |
| I3 | The change is refused (stale version, name taken) | No session ends | `a_refused_password_change_ends_no_session` |
| I4 | The title is merged, or its cover uploaded, while an accepted cover downloads | The download is dropped; file and address stay | `an_accepted_cover_is_stored_unless_the_title_changed_meanwhile` |
| I5 | The reader leaves the page right after confirming an *uploaded* cover (a re-download left while the accepted cover is still downloading loses it: known limit) | The write goes to its end | `an_upload_goes_to_its_end_when_the_reader_leaves` |

## Decisions

Taken under the project lead's mandate of 2026-12-27, to be reported.

1. **Compose refusal.** Without a password, `docker compose` stops and says: "set it in .env; if this install never had one, see chapter 8 of the manual".
2. **The acting administrator's session is kept** when they change their own password; their other sessions end.
3. **No proxy for covers.** `HTTP_PROXY` / `HTTPS_PROXY` are ignored for cover downloads: a proxy would connect in mybibli's place, past the address check.
4. **No start when the seeded accounts cannot be removed.** The process exits with code 1 and the reason in the log.

`MYBIBLI_ALLOW_PRIVATE_COVER_HOSTS` is for tests only: not in `.env.example` nor in the manual's table.

## Required in the release notes

Pulling the image does not change a compose file already installed. The notes must ask every operator whose `db:` service has a `ports:` block to follow the manual, chapter 8, "Closing the database port of an older compose file": new passwords in MariaDB and `.env`, block removed. They also say that a tool connecting to port 3306 of the host stops working.

## Statement → proof (Rule #26)

| Statement in the manual | Proof |
|---|---|
| `docker compose up` stops while a password is empty | `docker compose config` with none, one and both set, and with `.env.example` as shipped |
| The compose file builds the connection string from `MYSQL_*` | `docker-compose.yml`, `DATABASE_URL`; no `env_file` |
| The database is not published | `docker compose config`: one published port, mybibli's; `tests/compose_file.rs` |
| Former defaults `mybibli_password` / `root_password` | The replaced lines of `docker-compose.yml` |
| The steps of chapter 8 | Run in order with the real files, database service only, throwaway project: v1.31.2's compose file without passwords, then the new one (refused), the former defaults in `.env`, the three `ALTER USER`, the new values: healthy, port not published, new passwords accepted, old ones refused |
| Ending the sessions by hand (ch. 12) | Same container: the named user's session ends, another's does not |
| Edit sets a new password and ends the sessions (ch. 2) | `tests/password_change_sessions.rs` |

E2E: the compose file of the stack gains the opt-in; the cover specs (`cover-fallbacks.spec.ts`) prove it. To be run with the suite before the merge.

### Local gates — 2026-12-27

Clippy 0. Rust: 2193 unit and 1232 integration tests passed. Browser suite: 576 passed, 2 skipped.

## Senior Developer Review (AI)

### Pass 1 — 2026-12-27

No High, two Medium, nine Low, all fixed. Medium: a restore could still log the dump's values; the compose change did not reach an install that only pulls the image, hence the new section of manual chapter 8 and the release-notes requirement. Low: the Docker Hub snippet; no `Referer` from the sources' client; chapter 12 ends the sessions too; a false sentence of chapter 2; the E2E spec asserts the refusal's message; decisions numbered; the compose message names the manual; the IPv6 limit and a more general wording in the threat model.

### Pass 2 — 2026-12-27

No High, one Medium, two Low, all fixed. Medium: an install without passwords was sent to steps whose first command the compose file refused → today's passwords are written first, the section also covers that refusal, and the steps were run with the real files. Low: `MYSQL_USER` may differ; the Docker Hub page on an existing install. Also corrected: chapter 6 described a password reset and an `/account` page that do not exist; the development database listens on this machine only.

### Pass 3 — 2026-12-27

No High, one Medium, four Low, all fixed, in the documentation only: the former values of the Docker Hub file are named; one password may need changing without the other; the backup comes once `.env` is filled; an external database is not concerned; an administrator changing their own password keeps the current session.

### Release check — 2026-12-27

An independent security check of the assembled release found no High or Medium. Its two Low are fixed here: a cover accepted in a re-download is written under the title's lock and only if the title did not change meanwhile; the development stack and the E2E mock server listen on this machine only.

The browser suite of story 23-8 then failed once on a cover upload: the page was left while the file was being written, and the image was lost (possible since story 23-6 writes the file synced and under the lock). The write now runs in its own task.

### Pass 4 — 2026-12-27

Nothing Medium. Three Low, accepted: a restore starting meanwhile refuses the write with the generic error; the wording of I5, made precise; no test asserts the audit row of an upload.
