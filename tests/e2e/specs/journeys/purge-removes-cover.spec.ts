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
 * and file.
 */
import { test, expect } from "@playwright/test";
import { loginAs } from "../../helpers/auth";
import { specIsbn } from "../../helpers/isbn";
import {
  deleteTitleFromPage,
  purgeTitleFromTrash,
  scanTitleWithMetadata,
  uploadCoverByHand,
} from "../../helpers/catalog";

test.describe("Story 21-2 — the purge removes the cover file", () => {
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
