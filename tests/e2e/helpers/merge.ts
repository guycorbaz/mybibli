/**
 * Shared steps of the merge journeys (epic 23, #591): the records to merge,
 * and the way to the comparison page of two titles.
 */
import { expect, type Page } from "@playwright/test";
import { selectFirstRealOption } from "./catalog";
import { expectHtmxProcessed } from "./htmx";
import { scanTitleAndVolume } from "./loans";

/** Scan a title with one volume; its number. */
export async function newTitle(page: Page, isbn: string, vcode: string): Promise<string> {
  await scanTitleAndVolume(page, isbn, vcode);
  await page.goto(`/scan?code=${isbn}`);
  await page.waitForURL(/\/title\/\d+/);
  const id = page.url().match(/\/title\/(\d+)/)![1]!;
  // Its metadata arrived: a fetch ending later would change the record.
  await expect(async () => {
    await page.goto(`/title/${id}`);
    await expect(page.locator("#title-metadata h1")).toContainText(/Test Title/, { timeout: 500 });
  }).toPass({ timeout: 15000 });
  return id;
}

/** Empty a title's ISBN by hand. */
export async function clearIsbn(page: Page, id: string): Promise<void> {
  await page.goto(`/title/${id}`);
  await page.locator(`button[hx-get="/title/${id}/edit"]`).click();
  await expectHtmxProcessed(page.locator("#edit-title-submit"));
  await page.locator("#edit-isbn").fill("");
  await page.locator("#edit-title-submit").click();
  await expect(page.locator("#edit-title-submit")).toHaveCount(0);
}

export async function openMergePage(page: Page, kept: string, duplicate: string): Promise<void> {
  await page.goto(`/title/${kept}`);
  await page.locator("#title-merge").click();
  await page.locator("#merge-duplicate").fill(`#${duplicate}`);
  await page.locator("#merge-duplicate-listbox").getByRole("option", { name: new RegExp(`#${duplicate}$`) }).click();
  await page.locator("#merge-continue").click();
  await expect(page.locator("#merge-form")).toBeVisible();
}

/** Credit `name` on the title at `href`, the page shown, by hand. */
export async function creditByHand(page: Page, href: string, name: string): Promise<void> {
  await page.locator(`button[hx-get="${href}/contributor-form"]`).click();
  const form = page.locator("#contributor-form-slot form");
  await expectHtmxProcessed(form);
  await form.locator("#contributor-name-input").fill(name);
  await selectFirstRealOption(form.locator("#contributor-role-select"));
  const added = page.waitForResponse("**/catalog/contributors/add");
  await form.locator('button[type="submit"]').click();
  expect((await added).ok()).toBe(true);
}

/** Scan a title, credit `name` on it by hand, return the title's address. */
export async function creditOnNewTitle(page: Page, isbn: string, name: string): Promise<string> {
  await page.goto("/catalog");
  await page.locator("#scan-field").fill(isbn);
  await page.locator("#scan-field").press("Enter");
  await page.waitForSelector(".feedback-skeleton, .feedback-entry");
  await page.goto(`/scan?code=${isbn}`);
  await page.waitForURL(/\/title\/\d+/);
  const href = new URL(page.url()).pathname;
  await creditByHand(page, href, name);
  return href;
}
