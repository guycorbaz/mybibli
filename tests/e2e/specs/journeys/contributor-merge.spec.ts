/**
 * Story 23-4 (#591) — an administrator merges a duplicate contributor: picks
 * it in the search field, chooses the values to keep, confirms, and finds
 * both titles under one name.
 *
 * Spec ID "CZ". The contributors' names are unique per run.
 */
import { test, expect, type Page } from "@playwright/test";
import { checkAccessibility } from "../../helpers/accessibility";
import { loginAs } from "../../helpers/auth";
import { selectFirstRealOption } from "../../helpers/catalog";
import { expectHtmxProcessed } from "../../helpers/htmx";
import { specIsbn } from "../../helpers/isbn";
import { confirmModal } from "../../helpers/modal";

/** Scan a title, credit `name` on it by hand, return the title's address. */
async function creditOnNewTitle(page: Page, isbn: string, name: string): Promise<string> {
  await page.goto("/catalog");
  await page.locator("#scan-field").fill(isbn);
  await page.locator("#scan-field").press("Enter");
  await page.waitForSelector(".feedback-skeleton, .feedback-entry");
  await page.goto(`/scan?code=${isbn}`);
  await page.waitForURL(/\/title\/\d+/);
  const href = new URL(page.url()).pathname;
  await page.locator(`button[hx-get="${href}/contributor-form"]`).click();
  const form = page.locator("#contributor-form-slot form");
  await expectHtmxProcessed(form);
  await form.locator("#contributor-name-input").fill(name);
  await selectFirstRealOption(form.locator("#contributor-role-select"));
  const added = page.waitForResponse("**/catalog/contributors/add");
  await form.locator('button[type="submit"]').click();
  expect((await added).ok()).toBe(true);
  return href;
}

test("an administrator merges a duplicate contributor", async ({ page }) => {
  await loginAs(page, "admin");
  const run = Date.now();
  const keptName = `CZ Pierre Seron ${run}`;
  const duplicateName = `CZ Seron, ${run}`;
  const first = await creditOnNewTitle(page, specIsbn("CZ", 1), keptName);
  const second = await creditOnNewTitle(page, specIsbn("CZ", 2), duplicateName);

  await page.goto(first);
  await page.locator('a[href^="/contributor/"]', { hasText: keptName }).first().click();
  await page.waitForURL(/\/contributor\/\d+$/);
  const keptHref = new URL(page.url()).pathname;
  await page.locator("#contributor-merge").click();

  // Nothing chosen: refused next to the field.
  await page.locator("#merge-continue").click();
  await expect(page.locator("#merge-duplicate-error")).toBeVisible();

  await page.locator("#merge-duplicate").fill(duplicateName);
  await page.locator("#merge-duplicate-listbox").getByRole("option", { name: duplicateName, exact: true }).click();
  await page.locator("#merge-continue").click();
  await expect(page.locator("#merge-titles-kept")).toHaveText("1");
  await expect(page.locator("#merge-titles-duplicate")).toHaveText("1");

  await checkAccessibility(page);

  // The box names the name that goes, whichever is chosen.
  const remember = page.locator("label", { has: page.locator("#merge-remember") });
  await expect(page.locator("#merge-name-kept")).toBeChecked();
  await expect(remember.locator("span:visible")).toContainText(new RegExp(`[“«] ?${duplicateName}`));
  await page.locator("#merge-name-duplicate").check();
  await expect(remember.locator("span:visible")).toContainText(new RegExp(`[“«] ?${keptName}`));
  await page.locator("#merge-name-kept").check();

  // Cancel first: nothing happens. Then confirm.
  await page.locator("#merge-submit").click();
  const dialog = page.locator("#modal-slot dialog[open]");
  await expect(dialog).toContainText(/Make a backup first|Faites d’abord une sauvegarde/);
  await dialog.locator("[data-modal-cancel]").click();
  await expect(dialog).toHaveCount(0);
  await expect(page.locator("#merge-submit")).toBeFocused();
  await page.locator("#merge-submit").click();
  await confirmModal(page);
  await expect(page.locator("#merge-panel .feedback-entry")).toContainText(duplicateName);
  await expect(dialog).toHaveCount(0);
  await expect(page.locator("#merge-done-link")).toBeFocused();

  await page.locator("#merge-done-link").click();
  await page.waitForURL(`**${keptHref}`);
  await expect(page.locator(`main a[href="${first}"]`)).toBeVisible();
  await expect(page.locator(`main a[href="${second}"]`)).toBeVisible();
  await expect(page.locator("#remembered-names")).toContainText(duplicateName);

  await page.locator("#remembered-names button").click();
  await expect(page.locator("#remembered-names")).toHaveCount(0);
  await expect(page.locator("h1")).toHaveText(keptName);
});

test("a merge confirmed after a change is refused in the dialog", async ({ page }) => {
  await loginAs(page, "admin");
  const run = Date.now();
  await creditOnNewTitle(page, specIsbn("CZ", 3), `CZ Kept ${run}`);
  const titleHref = await creditOnNewTitle(page, specIsbn("CZ", 4), `CZ Other ${run}`);
  await page.goto(titleHref);
  const other = page.locator('a[href^="/contributor/"]', { hasText: `CZ Other ${run}` }).first();
  const otherId = (await other.getAttribute("href"))!.match(/\d+/)![0];
  await page.goto(`/title/${titleHref.match(/\d+/)![0]}`);
  const found = await page.request.get(`/contributor/${otherId}/merge/search?q=${encodeURIComponent(`CZ Kept ${run}`)}`);
  const keptId = (await found.json())[0].id;

  // Two pages of the same merge: the first is confirmed, then the second.
  const second = await page.context().newPage();
  for (const p of [page, second]) {
    await p.goto(`/contributor/${keptId}/merge?duplicate=${otherId}`);
    await p.locator("#merge-submit").click();
    await expect(p.locator("#modal-slot dialog[open]")).toBeVisible();
  }
  await confirmModal(page);
  await expect(page.locator("#merge-done-link")).toBeVisible();
  await confirmModal(second);
  await expect(second.locator("#modal-slot dialog[open] [data-modal-error]")).toContainText(
    /Nothing was merged|Rien n[’']a été fusionné/,
  );
  await second.close();
});
