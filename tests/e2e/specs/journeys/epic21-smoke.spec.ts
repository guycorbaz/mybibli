/**
 * Story 21-10 — Epic 21 smoke test (Foundation Rule #7): what the epic
 * changed, end to end, from a blank browser. If this test fails, epic 21 is
 * not done.
 *
 * Journey:
 *   blank context → loginAs(admin) → a series of its own, edited and saved
 *   from a second page, then saved from the first: the conflict sits above
 *   the form, which shows the latest values (21-3) → a location of its own,
 *   saved with an empty name: the refusal sits under the name field, not in
 *   the feedback list (21-3) → its L-code typed in lowercase on /catalog
 *   activates it (21-8, D12) → a new title and volume scanned, then
 *   shelved on it by its L-code: its /locations row reads "1 volume"
 *   (21-4) → a title of its own with a cover uploaded by hand, moved to
 *   the Trash, then permanently deleted through the modal:
 *   `/covers/<id>.jpg` answers 404 (21-2).
 *
 * The cover file is removed only while no backup holds the guard (21-2,
 * D2), and a scheduled backup check holds it while it writes: like
 * purge-removes-cover.spec.ts, the spec turns automatic backups off for its
 * run and puts the saved interval back afterwards. That is an instance-wide
 * setting, so the spec runs alone in its own Playwright project,
 * `instance-epic21-smoke`, after every other test but the restores (story
 * 21-10, AC4); run it alone with `--no-deps`.
 *
 * Data: spec id "E2". ISBNs `specIsbn("E2", …)` derived from the run stamp
 * and the attempt's slot; the V-code from the spec's block (`specVcode`);
 * series and location names run-stamped; the L-code drawn in bucket 9,
 * L9000–L9098, among the codes /locations does not list yet (no other spec
 * uses that range). Assertions only on this spec's rows (Rule #23).
 */
import { test, expect } from "@playwright/test";
import { loginAs } from "../../helpers/auth";
import { setBackupInterval } from "../../helpers/backups";
import { specIsbn } from "../../helpers/isbn";
import { specVcode, vcodeSlot } from "../../helpers/vcode";
import { simulateScan } from "../../helpers/scanner";
import {
  deleteTitleFromPage,
  purgeTitleFromTrash,
  scanTitleWithMetadata,
  titleIdFromSkeleton,
  uploadCoverByHand,
} from "../../helpers/catalog";
import { createLocation, freeLcodePair, locationIdByLcode } from "../../helpers/locations";

const RUN = Math.floor(Date.now() / 1000) % 20000;

const SERIES_CONFLICT =
  /someone changed this series after you opened the form|quelqu’un a modifié cette série/;
const REQUIRED = /This field is required|Ce champ est obligatoire/;
const DELETED_PERMANENTLY = /Deleted permanently|Supprimé définitivement/i;

let savedInterval: string | undefined;

test.describe("Epic 21 smoke — forms, location tree, lowercase L-code, cover purge", () => {
  test.beforeAll(async ({ browser }) => {
    const page = await browser.newPage();
    await loginAs(page, "admin");
    savedInterval = await setBackupInterval(page, "0");
    await page.close();
  });

  test.afterAll(async ({ browser }) => {
    if (savedInterval === undefined) return;
    const page = await browser.newPage();
    await loginAs(page, "admin");
    await setBackupInterval(page, savedInterval);
    await page.close();
  });

  test("a series conflict and a location refusal on their forms, a lowercase L-code, the tree count, a purged cover", async ({
    page,
    context,
  }) => {
    // Several scans, a metadata wait, an upload and a purge.
    test.setTimeout(180000);
    const slot = vcodeSlot();
    const base = ((RUN * 4 + slot) % 9000) * 10;
    const coverIsbn = specIsbn("E2", base + 1);
    const shelvedIsbn = specIsbn("E2", base + 2);
    const vcode = specVcode("E2", 0);
    const seriesName = `E2-Series-${RUN}-${slot}`;
    const locationName = `E2-Shelf-${RUN}-${slot}`;

    // A blank browser and a real login (Rule #7).
    await context.clearCookies();
    await loginAs(page);

    // AC1a — a series saved from a stale form (21-3).
    await page.goto("/series/new");
    await page.locator("#series-name").fill(seriesName);
    await page.locator("#series-form-submit").click();
    await expect(page).toHaveURL(/\/series\/\d+$/);
    const seriesId = page.url().match(/\/series\/(\d+)$/)![1]!;

    await page.goto(`/series/${seriesId}/edit`);
    await expect(page.locator("#series-name")).toHaveValue(seriesName);
    const other = await context.newPage();
    await other.goto(`/series/${seriesId}/edit`);
    await other.locator("#series-name").fill(`${seriesName} theirs`);
    await other.locator("#series-form-submit").click();
    await expect(other).toHaveURL(new RegExp(`/series/${seriesId}$`));
    await other.close();

    await page.locator("#series-name").fill(`${seriesName} mine`);
    await page.locator("#series-form-submit").click();
    const conflict = page.locator("#series-form-error");
    await expect(conflict).toBeVisible();
    await expect(conflict).toHaveAttribute("role", "alert");
    await expect(conflict).toHaveText(SERIES_CONFLICT);
    // Above the form, which shows the stored (latest) values.
    const conflictBox = await conflict.boundingBox();
    const formBox = await page.locator("form:has(#series-form-submit)").boundingBox();
    expect(conflictBox!.y + conflictBox!.height).toBeLessThanOrEqual(formBox!.y);
    await expect(page.locator("#series-name")).toHaveValue(`${seriesName} theirs`);

    // AC1b — a location saved with an empty name (21-3).
    const [lcode] = await freeLcodePair(page, 9, 0, 98);
    await createLocation(page, locationName, lcode);
    const locationId = await locationIdByLcode(page, lcode);
    await page.goto(`/locations/${locationId}/edit`);
    // Spaces pass the browser's `required`; the server refuses them.
    await page.locator("#edit-name").fill("   ");
    await page.locator("#edit-location-submit").click();
    const nameError = page.locator("#edit-name-error");
    await expect(nameError).toBeVisible();
    await expect(nameError).toHaveText(REQUIRED);
    await expect(page.locator("#edit-name")).toHaveAttribute("aria-invalid", "true");
    await expect(page.locator("#edit-name")).toHaveAttribute("aria-describedby", "edit-name-error");
    await expect(page.locator("#feedback-list")).not.toContainText(REQUIRED);
    await page.goto(`/location/${locationId}`);
    await expect(page.locator("h1")).toHaveText(locationName);

    // AC1e — the L-code typed in lowercase on /catalog activates it (21-8).
    await page.goto("/catalog");
    await simulateScan(page, "#scan-field", lcode.toLowerCase());
    await expect(
      page.locator("#feedback-list .feedback-entry").filter({ hasText: locationName }).first(),
    ).toBeVisible({ timeout: 10000 });
    await expect(page.locator("#guide-strip")).toContainText(locationName);

    // AC1c — a new title and volume, shelved there by scanning the L-code
    // after the V-code (a new title ends the batch mode the activation
    // started: catalog.rs, "A new title context invalidates … the batch
    // shelving mode"); its row on /locations reads the count in full (21-4).
    await page.goto("/catalog");
    await simulateScan(page, "#scan-field", shelvedIsbn);
    await titleIdFromSkeleton(page);
    await simulateScan(page, "#scan-field", vcode);
    await expect(
      page.locator("#feedback-list .feedback-entry").filter({ hasText: vcode }).first(),
    ).toBeVisible({ timeout: 10000 });
    await simulateScan(page, "#scan-field", lcode);
    const shelved = page
      .locator("#feedback-list .feedback-entry")
      .filter({ hasText: vcode })
      .filter({ hasText: locationName })
      .first();
    await expect(shelved).toBeVisible({ timeout: 10000 });
    await page.goto("/locations");
    const count = page.locator(`#tree-node-${locationId} > div [data-volume-count]`);
    // "1 volume" in English and in French alike.
    await expect(count).toHaveText(/^1 volume$/);
    await expect(count).toHaveAttribute("data-volume-count", "1");

    // AC1d — a permanent delete takes the cover file with it (21-2).
    const titleId = await scanTitleWithMetadata(page, coverIsbn);
    await uploadCoverByHand(page, titleId);
    expect((await page.request.get(`/covers/${titleId}.jpg`)).status(), "the uploaded cover").toBe(200);
    await deleteTitleFromPage(page, titleId);
    await purgeTitleFromTrash(page, titleId, coverIsbn);
    await expect(page.locator("#feedback-list")).toContainText(DELETED_PERMANENTLY);
    expect(
      (await page.request.get(`/covers/${titleId}.jpg`)).status(),
      "the cover file went with the title",
    ).toBe(404);
  });
});
