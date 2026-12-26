/**
 * Story 23-1 (#591) — the BnF's statement of responsibility is not a name.
 *
 * Without a 700 author entry, mybibli reads the statement (200 $f). It used
 * to store it whole as a contributor's name; now only a first part that is
 * plainly one name is credited, and a sentence credits nobody.
 *
 * Fixed, mock-keyed ISBNs (`BNF_STATEMENT_ISBNS` in the mock server).
 */
import { test, expect, type Page } from "@playwright/test";
import { loginAs } from "../../helpers/auth";

const NAME_THEN_TRANSLATOR_ISBN = "9780449000083";
const SENTENCE_ISBN = "9780449000090";

/** Scan on /catalog, then reload the title page until the fetch has landed. */
async function scanAndOpenTitle(page: Page, isbn: string, expected: string) {
  await page.goto("/catalog");
  const scanField = page.locator("#scan-field");
  await scanField.fill(isbn);
  await scanField.press("Enter");
  await page.waitForSelector(".feedback-skeleton, .feedback-entry", { timeout: 10000 });

  await page.goto(`/?q=${isbn}`);
  const titleLink = page
    .locator('#browse-results table.browse-table tbody tr td a[href^="/title/"]')
    .first();
  await expect(titleLink).toBeVisible({ timeout: 15000 });
  const href = (await titleLink.getAttribute("href"))!;
  await expect(async () => {
    await page.goto(href);
    await expect(page.locator("main")).toContainText(expected, { timeout: 1000 });
  }).toPass({ timeout: 30000 });
}

test.describe("BnF record without an author entry (story 23-1)", () => {
  test("the name that opens the statement is credited alone", async ({ page }) => {
    await loginAs(page, "librarian");
    await scanAndOpenTitle(page, NAME_THEN_TRANSLATOR_ISBN, "Les marées de verre");

    // The credit follows the title in the same background task.
    const credits = page.locator('main a[href^="/contributor/"]');
    await expect(async () => {
      await page.reload();
      await expect(credits).toHaveCount(1, { timeout: 1000 });
    }).toPass({ timeout: 15000 });
    await expect(credits).toHaveText("Nadia Volmer");
  });

  test("a statement that is a sentence credits nobody", async ({ page }) => {
    await loginAs(page, "librarian");
    await scanAndOpenTitle(page, SENTENCE_ISBN, "Les dunes de papier");
    // The statement itself stays on the page; no contributor is made of it.
    await expect(page.locator("main")).toContainText("dessins de Mirko Tavel");
    // The credit would be written right after the title: the first scan's
    // credit, made the same way, is awaited above; here the search is asked
    // again for a moment before an empty answer is believed.
    for (let i = 0; i < 3; i++) {
      await page.reload();
      await expect(page.locator('main a[href^="/contributor/"]')).toHaveCount(0);
    }
    const found = await page.request.get("/catalog/contributors/search?q=Mirko%20Tavel");
    expect(await found.json()).toEqual([]);
  });
});
