/**
 * Story 23-12 — Epic 23 smoke test (Foundation Rule #7): a tidy catalogue, in
 * the reader's language, from a blank browser. If this test fails, epic 23 is
 * not done.
 *
 * Journey:
 *   blank context → loginAs(admin) → a book scanned twice, each record with
 *   its volume and its spelling of the author → the second merged from the
 *   first one's page, both lists of contributors kept (23-5, 23-6) → the
 *   volume listed on the kept title → the two contributors merged (23-4) →
 *   the kept one's page lists the remembered name → signed out, the interface
 *   switched to German, the volume's page read in German (23-2).
 *
 * The language is switched by a visitor: a signed-in user's choice is stored
 * on the seeded user, shared with the other specs.
 *
 * Data: spec id "EM"; the contributors' names are unique per run. Assertions
 * only on this spec's rows (Rule #23).
 */
import { test, expect } from "@playwright/test";
import { loginAs, logout } from "../../helpers/auth";
import { expectHtmxProcessed } from "../../helpers/htmx";
import { specIsbn } from "../../helpers/isbn";
import { clearIsbn, creditByHand, newTitle, openMergePage } from "../../helpers/merge";
import { confirmModal } from "../../helpers/modal";
import { specVcode } from "../../helpers/vcode";

test("Epic 23 smoke — two titles and two contributors merged, the volume read in German", async ({ page, context }) => {
  // Two scans with their metadata, two merges.
  test.setTimeout(120000);
  const run = Date.now();
  const keptName = `EM Pierre Seron ${run}`;
  const duplicateName = `EM Seron ${run}`;
  const vcode = specVcode("EM", 1);

  await context.clearCookies();
  await loginAs(page, "admin");
  const kept = await newTitle(page, specIsbn("EM", 0), specVcode("EM", 0));
  await creditByHand(page, `/title/${kept}`, keptName);
  const duplicate = await newTitle(page, specIsbn("EM", 1), vcode);
  await creditByHand(page, `/title/${duplicate}`, duplicateName);
  await clearIsbn(page, duplicate);

  // The two titles, with the contributors of both.
  await openMergePage(page, kept, duplicate);
  await page.locator("#merge-contributors-both").check();
  await expectHtmxProcessed(page.locator("#merge-form"));
  await page.locator("#merge-submit").click();
  await confirmModal(page);
  await page.locator("#merge-done-link").click();
  await page.waitForURL(new RegExp(`/title/${kept}$`));
  await expect(page.locator("#title-volumes-list")).toContainText(vcode);

  // The two contributors, from the kept one's page.
  await expect(page.locator('a[href^="/contributor/"]', { hasText: duplicateName })).toBeVisible();
  await page.locator('a[href^="/contributor/"]', { hasText: keptName }).click();
  await page.waitForURL(/\/contributor\/\d+$/);
  await page.locator("#contributor-merge").click();
  await page.locator("#merge-duplicate").fill(duplicateName);
  await page.locator("#merge-duplicate-listbox").getByRole("option", { name: duplicateName, exact: true }).click();
  await page.locator("#merge-continue").click();
  await expectHtmxProcessed(page.locator("#merge-form"));
  await page.locator("#merge-submit").click();
  await confirmModal(page);
  await page.locator("#merge-done-link").click();
  await page.waitForURL(/\/contributor\/\d+$/);
  await expect(page.locator("#remembered-names")).toContainText(duplicateName);
  await page.locator(`main a[href="/title/${kept}"]`).click();
  await page.waitForURL(new RegExp(`/title/${kept}$`));
  await expect(page.locator('a[href^="/contributor/"]', { hasText: keptName })).toHaveCount(1);
  await expect(page.locator('a[href^="/contributor/"]', { hasText: duplicateName })).toHaveCount(0);

  // The volume's page, switched to German by a visitor.
  await page.goto(`/scan?code=${vcode}`);
  await page.waitForURL(/\/volume\/\d+$/);
  const volumePage = page.url();
  await logout(page);
  await page.goto(volumePage);
  await page.locator("#lang-select").selectOption("de");
  await expect(page.locator("html")).toHaveAttribute("lang", "de");
  await expect(page).toHaveURL(volumePage);
  await expect(page.locator(`#volume-title-row a[href="/title/${kept}"]`)).toBeVisible();
  await expect(page.locator("main")).toContainText("Zustand");
  await expect(page.locator("main")).toContainText("Ausgabe");
});
