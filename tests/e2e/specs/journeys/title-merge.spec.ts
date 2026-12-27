/**
 * Story 23-5 (#591) — an administrator compares two records of the same book
 * before a merge: finds the duplicate, sees both side by side with the choices
 * and what will move; a pair with two ISBNs is refused with its reason.
 *
 * Spec ID "TM". Asserts only on its own titles (Rule #23).
 */
import { test, expect, type Page } from "@playwright/test";
import { checkAccessibility } from "../../helpers/accessibility";
import { loginAs } from "../../helpers/auth";
import { expectHtmxProcessed } from "../../helpers/htmx";
import { specIsbn } from "../../helpers/isbn";
import { scanTitleAndVolume } from "../../helpers/loans";
import { specVcode } from "../../helpers/vcode";

/** Scan a title with one volume; its number. */
async function newTitle(page: Page, isbn: string, vcode: string): Promise<string> {
  await scanTitleAndVolume(page, isbn, vcode);
  await page.goto(`/scan?code=${isbn}`);
  await page.waitForURL(/\/title\/\d+/);
  return page.url().match(/\/title\/(\d+)/)![1]!;
}

async function openMergePage(page: Page, kept: string, duplicate: string): Promise<void> {
  await page.goto(`/title/${kept}`);
  await page.locator("#title-merge").click();
  await page.locator("#merge-duplicate").fill(`#${duplicate}`);
  await page.locator("#merge-duplicate-listbox").getByRole("option", { name: new RegExp(`#${duplicate}$`) }).click();
  await page.locator("#merge-continue").click();
  await expect(page.locator("#merge-form")).toBeVisible();
}

test("an administrator compares two titles before a merge", async ({ page }) => {
  await loginAs(page, "admin");
  const vcode = specVcode("TM", 1);
  const kept = await newTitle(page, specIsbn("TM", 1), specVcode("TM", 0));
  const duplicate = await newTitle(page, specIsbn("TM", 2), vcode);

  // Two ISBNs: two editions, refused with the reason.
  await openMergePage(page, kept, duplicate);
  await expect(page.locator("#merge-refused")).toContainText(/different editions|éditions différentes/);
  await expect(page.locator("#merge-form input[type=radio]")).toHaveCount(0);

  // Without its ISBN, the second record is a duplicate. Its metadata first: a
  // fetch ending while the form is open would refuse the save.
  await expect(async () => {
    await page.goto(`/title/${duplicate}`);
    await expect(page.locator("#title-metadata h1")).toContainText("Test Title", { timeout: 500 });
  }).toPass({ timeout: 15000 });
  await page.locator(`button[hx-get="/title/${duplicate}/edit"]`).click();
  await expectHtmxProcessed(page.locator("#edit-title-submit"));
  await page.locator("#edit-isbn").fill("");
  await page.locator("#edit-title-submit").click();
  await expect(page.locator("#edit-title-submit")).toHaveCount(0);

  // Nothing chosen: refused next to the field.
  await page.goto(`/title/${kept}/merge`);
  await page.locator("#merge-continue").click();
  await expect(page.locator("#merge-duplicate-error")).toBeVisible();

  await openMergePage(page, kept, duplicate);
  await expect(page.locator("#merge-refused")).toHaveCount(0);
  const isbnKept = page.locator("#merge-isbn-kept");
  await expect(isbnKept).toBeChecked();
  await expect(page.locator("#merge-moving-volumes")).toContainText(vcode);
  await checkAccessibility(page);

  // The choice works with the keyboard.
  await isbnKept.focus();
  await page.keyboard.press("ArrowRight");
  await expect(page.locator("#merge-isbn-duplicate")).toBeChecked();

  // Nothing was written: the volume is still on the duplicate.
  await page.goto(`/title/${duplicate}`);
  await expect(page.locator("#title-volumes-list")).toContainText(vcode);
});

test("a librarian has no merge", async ({ page }) => {
  await loginAs(page, "librarian");
  const id = await newTitle(page, specIsbn("TM", 3), specVcode("TM", 2));
  await expect(page.locator("#title-merge")).toHaveCount(0);
  const answer = await page.request.get(`/title/${id}/merge`);
  expect(answer.status()).toBe(403);
});
