/**
 * Story 21-2 E2E (#744, D2, AC8) — a title permanently deleted from the
 * Trash takes its cover file with it.
 *
 * Real journey from a blank browser (loginAs admin): a title of its own
 * ISBN (specIsbn("PG", 1)), a cover uploaded on its page (served at
 * `/covers/<id>.jpg`), the title deleted to the Trash, then permanently
 * deleted through the type-to-confirm modal; `/covers/<id>.jpg` then
 * answers 404.
 *
 * The removal is skipped while a backup holds the guard (D2), and parallel
 * specs press "Back up now": this spec runs in its own Playwright project
 * after every other test (`instance-purge-cover`, playwright.config.ts);
 * run it alone with `--no-deps`. Rule #23: it asserts only on its own title
 * and file. A scheduled backup check also holds the guard for a moment:
 * the spec turns automatic backups off for its run and puts the saved
 * interval back afterwards (it is alone in its project).
 */
import { test, expect, type Page } from "@playwright/test";
import { loginAs } from "../../helpers/auth";
import { specIsbn } from "../../helpers/isbn";
import {
  deleteTitleFromPage,
  purgeTitleFromTrash,
  scanTitleWithMetadata,
  uploadCoverByHand,
} from "../../helpers/catalog";

/** Save the automatic-backup interval from Admin → System; returns the previous one. */
async function setBackupInterval(page: Page, hours: string): Promise<string> {
  await page.goto("/admin?tab=system", { waitUntil: "domcontentloaded" });
  const select = page.locator("#backup-interval");
  const before = await select.inputValue();
  await select.selectOption(hours);
  const saved = page.waitForResponse(
    (r) => new URL(r.url()).pathname === "/admin/system/backups" && r.request().method() === "POST",
  );
  await page.locator("#admin-system-backups-submit").click();
  expect((await saved).status()).toBe(200);
  return before;
}

let savedInterval: string | undefined;

test.describe("Story 21-2 — the purge removes the cover file", () => {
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

  test("a title permanently deleted from the Trash leaves no cover file", async ({ page }) => {
    // Scan, metadata, upload, delete, purge: longer than the default 30 s.
    test.setTimeout(120000);
    await page.context().clearCookies();
    await loginAs(page, "admin");

    const isbn = specIsbn("PG", 1);
    const id = await scanTitleWithMetadata(page, isbn);
    await uploadCoverByHand(page, id);
    const before = await page.request.get(`/covers/${id}.jpg`);
    expect(before.status(), "the uploaded cover is served").toBe(200);

    await deleteTitleFromPage(page, id);
    // In the Trash the title keeps its cover (it can be restored).
    expect((await page.request.get(`/covers/${id}.jpg`)).status()).toBe(200);

    await purgeTitleFromTrash(page, id, isbn);
    await expect(page.locator("#feedback-list")).toContainText(
      /Deleted permanently|Supprimé définitivement|Endgültig gelöscht|Eliminato definitivamente/i,
    );
    const after = await page.request.get(`/covers/${id}.jpg`);
    expect(after.status(), "the cover file went with the title").toBe(404);
  });
});
