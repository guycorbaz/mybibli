import { defineConfig } from "@playwright/test";
import { tmpdir } from "os";
import { join } from "path";
import { ean13Modules, writeY4m } from "./helpers/barcode";
import { specIsbn } from "./helpers/isbn";

/**
 * Camera scan — its spec runs in a browser whose fake camera shows the
 * EAN-13 of `specIsbn("WC", 1)` (a still Y4M video written here, before the
 * browser starts), with the camera permission granted.
 */
const CAMERA_SPEC = /journeys\/camera-scan\.spec\.ts/;
const CAMERA_ISBN = specIsbn("WC", 1);
const CAMERA_VIDEO = writeY4m(
  join(tmpdir(), "mybibli-e2e", `camera-${CAMERA_ISBN}.y4m`),
  ean13Modules(CAMERA_ISBN),
);

/** Specs that change instance-wide settings (story 19-2): run last, alone. */
const SETTINGS_SPEC = /journeys\/admin-system-settings\.spec\.ts/;
const SESSION_TIMEOUT_SPEC = /journeys\/session-inactivity-timeout\.spec\.ts/;
/** Story 19-8 — replaces the whole database and logs everyone out: last of all. */
const RESTORE_SPEC = /journeys\/admin-backup-restore\.spec\.ts/;
/**
 * Story 19-9 — the cover repair acts on the whole instance (every orphan
 * file deleted, every missing cover address cleared): after every other
 * test, alone, and before the restore.
 */
const COVER_CHECK_SPEC = /journeys\/admin-cover-check\.spec\.ts/;
/**
 * Story 21-2 — the purge removes a cover file only while no backup holds
 * the guard, and parallel specs write backups: after them, alone.
 */
const PURGE_COVER_SPEC = /journeys\/purge-removes-cover\.spec\.ts/;
/**
 * Story 21-10 — the epic 21 smoke permanently deletes a title and checks its
 * cover file is gone, which holds only while no backup holds the guard
 * (21-2, D2): it turns the backup schedule off for its run, so alone.
 */
const EPIC21_SMOKE_SPEC = /journeys\/epic21-smoke\.spec\.ts/;
/**
 * Story 22-2 — renames the default genre, which every other worker's scans
 * receive, then puts it back: after them, alone.
 */
const DEFAULT_GENRE_SPEC = /journeys\/admin-default-genre\.spec\.ts/;
/** Story 19-10 — the epic 19 smoke restores a backup too: after the restore spec. */
const EPIC19_SMOKE_SPEC = /journeys\/epic19-smoke\.spec\.ts/;
const INSTANCE_WIDE_SPECS = [
  SETTINGS_SPEC,
  SESSION_TIMEOUT_SPEC,
  DEFAULT_GENRE_SPEC,
  COVER_CHECK_SPEC,
  PURGE_COVER_SPEC,
  EPIC21_SMOKE_SPEC,
  RESTORE_SPEC,
  EPIC19_SMOKE_SPEC,
];

export default defineConfig({
  testDir: "./specs",
  // Per-spec unique ISBNs (helpers/isbn.ts) + per-test loginAs() sessions
  // ensure full data isolation between parallel workers.
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 2 : 0,
  // Story 19-2 (D1) — a test that passes only on a retry is flaky, and a
  // flaky test fails CI: it is seen, diagnosed and fixed, never waved
  // through. Retries stay so the report shows which attempt failed.
  failOnFlakyTests: !!process.env.CI,
  // CI also prints each result in the job log (the failing assertion is
  // there without downloading the HTML report).
  reporter: process.env.CI ? [["list"], ["html", { open: "never" }]] : "html",
  use: {
    baseURL: process.env.BASE_URL || "http://localhost:8080",
    trace: "on-first-retry",
  },
  projects: [
    {
      name: "chromium",
      use: { browserName: "chromium" },
      testIgnore: [...INSTANCE_WIDE_SPECS, CAMERA_SPEC],
    },
    // Camera scan — a browser with a fake camera (see CAMERA_VIDEO). Not an
    // instance-wide spec: it runs alongside `chromium`, on its own rows.
    {
      name: "camera",
      testMatch: CAMERA_SPEC,
      use: {
        browserName: "chromium",
        permissions: ["camera"],
        launchOptions: {
          args: [
            "--use-fake-ui-for-media-stream",
            "--use-fake-device-for-media-stream",
            `--use-file-for-fake-video-capture=${CAMERA_VIDEO}`,
          ],
        },
      },
    },
    // Story 19-2 — specs that change an instance-wide setting while they run
    // (System settings saved; the session timeout dropped to 9 s) run after
    // every other test, one file at a time (a project each, chained):
    // `mode: "serial"` only serialises their own file, and the other
    // worker's sessions expired or showed the timeout toast meanwhile.
    // Cost accepted: a failure in `chromium` skips them (the job is red
    // anyway). Run one alone with `--no-deps`, or the whole suite runs first.
    {
      name: "instance-settings",
      use: { browserName: "chromium" },
      testMatch: SETTINGS_SPEC,
      dependencies: ["chromium"],
    },
    {
      name: "instance-session-timeout",
      use: { browserName: "chromium" },
      testMatch: SESSION_TIMEOUT_SPEC,
      dependencies: ["instance-settings"],
    },
    // Story 22-2 — the default genre renamed and moved while it runs: a
    // parallel scan would land under the spec's genre. Alone: `--no-deps`.
    {
      name: "instance-default-genre",
      use: { browserName: "chromium" },
      testMatch: DEFAULT_GENRE_SPEC,
      dependencies: ["instance-session-timeout"],
    },
    // Story 19-9 — the cover repair deletes every orphan cover file and
    // clears every missing cover address of the instance, so it would
    // disturb the rows of parallel specs (Rule #23): after every other
    // test, alone. Before the restore, which stays last of all: the restore
    // logs everyone out and replaces the database and the covers folder
    // (as the epic 19 smoke after it).
    {
      name: "instance-cover-check",
      use: { browserName: "chromium" },
      testMatch: COVER_CHECK_SPEC,
      dependencies: ["instance-default-genre"],
    },
    // Story 21-2 — a permanent delete removes the title's cover file only
    // while no backup holds the guard (D2): after the specs that write
    // backups, alone, before the restore.
    {
      name: "instance-purge-cover",
      use: { browserName: "chromium" },
      testMatch: PURGE_COVER_SPEC,
      dependencies: ["instance-cover-check"],
    },
    // Story 21-10 (AC4) — the epic 21 smoke checks the same cover removal
    // and, like 21-2's spec, turns the backup schedule off while it runs:
    // its own project (two files saving and restoring the interval at once
    // would put back each other's value), after the specs that write
    // backups, before the restore. Alone: `--no-deps`.
    {
      name: "instance-epic21-smoke",
      use: { browserName: "chromium" },
      testMatch: EPIC21_SMOKE_SPEC,
      dependencies: ["instance-purge-cover"],
    },
    // Story 19-8 (AC9) — a restore replaces the whole database and logs
    // everyone out: after every other test, alone. It restores a backup
    // it wrote itself moments before, so the stack stays usable afterwards
    // (the library it found, the seeded users). The epic 19 smoke runs in
    // its own project after it.
    {
      name: "instance-restore",
      use: { browserName: "chromium" },
      testMatch: RESTORE_SPEC,
      dependencies: ["instance-epic21-smoke"],
    },
    // Story 19-10 (D1) — the epic 19 smoke restores a backup as well, so it
    // cannot share `instance-restore`: with `fullyParallel` the two files
    // would run at once on two workers, each restore logging the other out
    // and replacing its database. Its own project, last of all — after the
    // cover check too, whose repair would otherwise act on a database the
    // smoke has just replaced. Alone: `--no-deps`.
    {
      name: "instance-epic19-smoke",
      use: { browserName: "chromium" },
      testMatch: EPIC19_SMOKE_SPEC,
      dependencies: ["instance-restore"],
    },
  ],
});
