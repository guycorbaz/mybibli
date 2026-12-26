/**
 * Stories 23-5, 23-6 (#591) — an administrator merges two records of the same
 * book: finds the duplicate, sees both side by side with the choices and what
 * will move, confirms. A pair with two ISBNs, and a record changed meanwhile,
 * are refused with their reason.
 *
 * Story 23-11: the agent proposes the pair; a librarian reads both records and
 * why only an administrator decides; the administrator chooses and merges from
 * the proposal's page.
 *
 * Spec ID "TM". Asserts only on its own titles (Rule #23).
 */
import { test, expect, request as playwrightRequest, type Page } from "@playwright/test";
import { checkAccessibility } from "../../helpers/accessibility";
import { loginAs } from "../../helpers/auth";
import { expectHtmxProcessed } from "../../helpers/htmx";
import { specIsbn } from "../../helpers/isbn";
import { scanTitleAndVolume } from "../../helpers/loans";
import { mcpCallTool } from "../../helpers/mcp";
import { confirmModal } from "../../helpers/modal";
import { newProposeKey, revokeProposeKey } from "../../helpers/proposals";
import { specVcode } from "../../helpers/vcode";

/** Scan a title with one volume; its number. */
async function newTitle(page: Page, isbn: string, vcode: string): Promise<string> {
  await scanTitleAndVolume(page, isbn, vcode);
  await page.goto(`/scan?code=${isbn}`);
  await page.waitForURL(/\/title\/\d+/);
  const id = page.url().match(/\/title\/(\d+)/)![1]!;
  // Its metadata arrived: a fetch ending later would change the record.
  await expect(async () => {
    await page.goto(`/title/${id}`);
    await expect(page.locator("#title-metadata h1")).toContainText("Test Title", { timeout: 500 });
  }).toPass({ timeout: 15000 });
  return id;
}

/** Empty a title's ISBN by hand. */
async function clearIsbn(page: Page, id: string): Promise<void> {
  await page.goto(`/title/${id}`);
  await page.locator(`button[hx-get="/title/${id}/edit"]`).click();
  await expectHtmxProcessed(page.locator("#edit-title-submit"));
  await page.locator("#edit-isbn").fill("");
  await page.locator("#edit-title-submit").click();
  await expect(page.locator("#edit-title-submit")).toHaveCount(0);
}

async function openMergePage(page: Page, kept: string, duplicate: string): Promise<void> {
  await page.goto(`/title/${kept}`);
  await page.locator("#title-merge").click();
  await page.locator("#merge-duplicate").fill(`#${duplicate}`);
  await page.locator("#merge-duplicate-listbox").getByRole("option", { name: new RegExp(`#${duplicate}$`) }).click();
  await page.locator("#merge-continue").click();
  await expect(page.locator("#merge-form")).toBeVisible();
}

test("an administrator compares two titles, then merges them", async ({ page }) => {
  await loginAs(page, "admin");
  const vcode = specVcode("TM", 1);
  const kept = await newTitle(page, specIsbn("TM", 1), specVcode("TM", 0));
  const duplicate = await newTitle(page, specIsbn("TM", 2), vcode);

  // Two ISBNs: two editions, refused with the reason.
  await openMergePage(page, kept, duplicate);
  await expect(page.locator("#merge-refused")).toContainText(/different editions|éditions différentes/);
  await expect(page.locator("#merge-form input[type=radio]")).toHaveCount(0);

  // Without its ISBN, the second record is a duplicate.
  await clearIsbn(page, duplicate);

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
  await page.keyboard.press("ArrowLeft");
  await expect(isbnKept).toBeChecked();

  // Confirmed: the volume joins the kept title, which keeps its ISBN.
  await expectHtmxProcessed(page.locator("#merge-form"));
  await page.locator("#merge-submit").click();
  await confirmModal(page);
  await expect(page.locator("#merge-panel")).toContainText(/was merged|a été fusionné|merged into|fusionné/);
  await expect(page.locator("#merge-done-link")).toBeFocused();
  await page.locator("#merge-done-link").click();
  await page.waitForURL(new RegExp(`/title/${kept}$`));
  await expect(page.locator("#title-volumes-list")).toContainText(vcode);
  await expect(page.locator("#title-volumes-list")).toContainText(specVcode("TM", 0));
  await expect(page.locator("#title-metadata")).toContainText(specIsbn("TM", 1));
  expect((await page.request.get(`/title/${duplicate}`)).status()).toBe(404);
});

test("a title changed since the page was shown refuses the merge", async ({ page, context }) => {
  await loginAs(page, "admin");
  const kept = await newTitle(page, specIsbn("TM", 4), specVcode("TM", 3));
  const duplicate = await newTitle(page, specIsbn("TM", 5), specVcode("TM", 4));
  await clearIsbn(page, duplicate);
  await openMergePage(page, kept, duplicate);

  // Meanwhile, in another tab, the kept title is saved again.
  const other = await context.newPage();
  await clearIsbn(other, kept);
  await other.close();

  await expectHtmxProcessed(page.locator("#merge-form"));
  await page.locator("#merge-submit").click();
  await confirmModal(page);
  await expect(page.locator("#modal-slot [data-modal-error]")).toContainText(/changed|changé|modifi/);
  expect((await page.request.get(`/title/${duplicate}`)).status()).toBe(200);
});

test("a librarian has no merge", async ({ page }) => {
  await loginAs(page, "librarian");
  const id = await newTitle(page, specIsbn("TM", 3), specVcode("TM", 2));
  await expect(page.locator("#title-merge")).toHaveCount(0);
  const answer = await page.request.get(`/title/${id}/merge`);
  expect(answer.status()).toBe(403);
});

test("the agent proposes a merge, an administrator accepts it", async ({ page, baseURL }) => {
  test.setTimeout(90000);
  const key = await newProposeKey(page, "title-merge");
  const agent = await playwrightRequest.newContext({ baseURL: baseURL! });
  try {
    const vcode = specVcode("TM", 6);
    const kept = await newTitle(page, specIsbn("TM", 6), specVcode("TM", 5));
    const duplicate = await newTitle(page, specIsbn("TM", 7), vcode);
    const propose = () =>
      mcpCallTool(agent, key.plaintext, "propose_title_merge", {
        kept_id: Number(kept),
        duplicate_id: Number(duplicate),
        note: "Same edition, entered twice",
        sources: ["https://example.org/notice-tm"],
      });
    // Two ISBNs: refused to the agent as on the page.
    expect((await propose()).isError).toBe(true);
    await clearIsbn(page, duplicate);
    const filed = await propose();
    expect(filed.isError, JSON.stringify(filed.content)).toBe(false);
    const proposal = `/proposals/${filed.structuredContent.proposal_id as number}`;

    await page.context().clearCookies();
    await loginAs(page, "librarian");
    await page.goto(proposal);
    await expect(page.locator("#proposal-merge-admin-only")).toContainText(
      /only an administrator|seul un administrateur|Nur ein Administrator|solo un amministratore/,
    );
    await expect(page.locator("#merge-form")).toContainText(specIsbn("TM", 6));
    await expect(page.locator("#merge-submit, #proposal-reject-button, #merge-form input[type=radio]")).toHaveCount(0);
    await checkAccessibility(page);

    await page.context().clearCookies();
    await loginAs(page, "admin");
    await page.goto(proposal);
    await expect(page.locator("[data-merge-note]")).toHaveText("Same edition, entered twice");
    await expect(page.locator("#merge-isbn-kept")).toBeChecked();
    await checkAccessibility(page);
    await expectHtmxProcessed(page.locator("#merge-form"));
    await page.locator("#merge-submit").click();
    await confirmModal(page);
    await expect(page.locator("#merge-done-link")).toBeFocused();
    await page.locator("#merge-done-link").click();
    await page.waitForURL(new RegExp(`/title/${kept}$`));
    await expect(page.locator("#title-volumes-list")).toContainText(vcode);
    await page.goto(proposal);
    await expect(page.locator("#proposal-detail-body")).toHaveAttribute("data-proposal-status", "accepted");
  } finally {
    await agent.dispose();
    await revokeProposeKey(page, key.label);
  }
});
