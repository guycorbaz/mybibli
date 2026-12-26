import { test, expect } from "@playwright/test";
import { loginAs } from "../../helpers/auth";
import { titleIdFromSkeleton } from "../../helpers/catalog";
import { expectHtmxProcessed } from "../../helpers/htmx";
import { specIsbn } from "../../helpers/isbn";
import { vcodeSlot } from "../../helpers/vcode";

const ISBN_FOR_BOOK_DETECT = specIsbn("MT", 1);

/** `body` (12 digits) with its EAN-13 check digit. */
function ean13(body: string): string {
  const sum = [...body].reduce((acc, c, i) => acc + Number(c) * (i % 2 === 0 ? 1 : 3), 0);
  return `${body}${(10 - (sum % 10)) % 10}`;
}

test.describe("Media Type Scanning Journey", () => {
  test.beforeEach(async ({ page }) => {
    await loginAs(page);
  });

  test("UPC scan shows MediaTypeSelector disambiguation", async ({ page }) => {
    const scanField = page.locator("[data-mybibli-scan-field]");
    await scanField.fill("0093624738626");
    await scanField.press("Enter");

    // Should see disambiguation buttons (not direct metadata fetch)
    const selector = page.locator('[role="group"]');
    await expect(selector).toBeVisible({ timeout: 5000 });
    await expect(selector).toContainText("CD");
    await expect(selector).toContainText("DVD");
    await expect(selector).toContainText("Book");
  });

  test("UPC scan → select CD → MusicBrainz metadata loads", async ({
    page,
  }) => {
    const scanField = page.locator("[data-mybibli-scan-field]");
    await scanField.fill("0093624738626");
    await scanField.press("Enter");

    // Wait for MediaTypeSelector
    const cdButton = page.locator('button[role="radio"]', { hasText: "CD" });
    await expect(cdButton).toBeVisible({ timeout: 5000 });
    await cdButton.click();

    // Should see skeleton feedback (metadata fetching)
    const feedback = page.locator(".feedback-skeleton");
    await expect(feedback).toBeVisible({ timeout: 5000 });
  });

  // #817, #812, #820 — the source's language was not read, so every CD and
  // film took the default one; TMDb was not asked in the instance's language.
  // The mock answers these barcodes by prefix (MusicBrainz: "deu"; TMDb: "es",
  // titled in French when asked in French, the test instance's default).
  for (const { type, prefix, title, language } of [
    { type: "CD", prefix: "50123456780", title: "Album In German", language: "de" },
    { type: "DVD", prefix: "50123456781", title: "Film En Version Originale", language: "es" },
  ]) {
    test(`a scanned ${type} takes the language its source names`, async ({ page }) => {
      const barcode = ean13(`${prefix}${vcodeSlot() % 10}`);
      await page.goto("/catalog");
      const scanField = page.locator("[data-mybibli-scan-field]");
      await scanField.fill(barcode);
      await scanField.press("Enter");
      const button = page.getByRole("radio", { name: new RegExp(`\\b${type}\\b`) });
      await expect(button).toBeVisible({ timeout: 10000 });
      await expectHtmxProcessed(button);
      await button.click();
      const id = await titleIdFromSkeleton(page);
      await expect(async () => {
        await page.goto(`/title/${id}`);
        await expect(page.locator("h1").filter({ hasText: title })).toHaveCount(1);
      }).toPass({ timeout: 30000 });
      await page.getByRole("button", { name: /Edit metadata|Modifier les métadonnées/i }).click();
      await expectHtmxProcessed(page.locator("#title-edit-form"));
      await expect(page.locator("#edit-language")).toHaveValue(language);
    });
  }

  test("UPC scan → select DVD → OMDb metadata loads", async ({ page }) => {
    const scanField = page.locator("[data-mybibli-scan-field]");
    await scanField.fill("5051889004578");
    await scanField.press("Enter");

    // Wait for MediaTypeSelector
    const dvdButton = page.locator('button[role="radio"]', { hasText: "DVD" });
    await expect(dvdButton).toBeVisible({ timeout: 5000 });
    await dvdButton.click();

    // Should see skeleton feedback
    const feedback = page.locator(".feedback-skeleton");
    await expect(feedback).toBeVisible({ timeout: 5000 });
  });

  test("ISBN scan auto-detects Book, no disambiguation needed", async ({
    page,
  }) => {
    const scanField = page.locator("[data-mybibli-scan-field]");
    await scanField.fill(ISBN_FOR_BOOK_DETECT);
    await scanField.press("Enter");

    // Should see skeleton feedback directly (no disambiguation)
    const feedback = page.locator("#feedback-list");
    await expect(feedback).toBeVisible({ timeout: 5000 });

    // Should NOT see disambiguation buttons
    const selector = page.locator('[role="group"]');
    await expect(selector).not.toBeVisible({ timeout: 2000 });
  });

  test("MediaTypeSelector buttons have accessible attributes", async ({
    page,
  }) => {
    const scanField = page.locator("[data-mybibli-scan-field]");
    await scanField.fill("0093624738626");
    await scanField.press("Enter");

    const group = page.locator('[role="group"]');
    await expect(group).toBeVisible({ timeout: 5000 });
    await expect(group).toHaveAttribute("aria-label");

    const buttons = page.locator('button[role="radio"]');
    const count = await buttons.count();
    expect(count).toBe(6); // Book, BD, CD, DVD, Magazine, Report
  });
});

test.describe("Media Type Scanning Smoke Test", () => {
  test("blank browser → login → scan UPC → select type → verify", async ({
    page,
  }) => {
    // Real login via shared helper (Foundation Rule #7 — smoke tests must use loginAs)
    await loginAs(page);

    // Scan UPC
    const scanField = page.locator("[data-mybibli-scan-field]");
    await scanField.fill("0093624738626");
    await scanField.press("Enter");

    // Select CD type
    const cdButton = page.locator('button[role="radio"]', { hasText: "CD" });
    await expect(cdButton).toBeVisible({ timeout: 5000 });
    await cdButton.click();

    // Verify: should see some feedback (skeleton or resolved)
    const feedbackList = page.locator("#feedback-list");
    await expect(feedbackList).toBeVisible();
  });
});
