import { test, expect } from "@playwright/test";
import { loginAs } from "../../helpers/auth";
import { specIsbn } from "../../helpers/isbn";
import { waitForDuplicateScanWindow } from "../../helpers/scanner";
import { scanTitleWithMetadata, titleIdFromSkeleton, uploadCoverByHand } from "../../helpers/catalog";
import { vcodeSlot } from "../../helpers/vcode";

const COVER_ISBN = "9780201633610"; // Google Books mock — Design Patterns, has thumbnail URL
/**
 * Story 21-6 — one ISBN per attempt (`base + vcodeSlot()`), each test in its
 * own range of 1000 seqs, so no attempt of one meets a title of the other.
 */
const UPLOADED_COVER_BASE = 1000;
const NO_COVER_BASE = 2000;
const ALT_TEXT_BASE = 3000;
/** `cover.no_cover`, the placeholder's accessible name (EN | FR). */
const NO_COVER = /No cover available|Pas de couverture disponible/;

test.describe("Cover Image Journey", () => {
  test.beforeEach(async ({ page }) => {
    await loginAs(page);
  });

  test("scan ISBN → metadata resolves → cover image or placeholder appears", async ({
    page,
  }) => {
    const scanField = page.locator("[data-mybibli-scan-field]");
    await scanField.fill(COVER_ISBN);
    await scanField.press("Enter");

    // Wait for skeleton feedback
    await page.waitForSelector(".feedback-skeleton, .feedback-entry", { timeout: 5000 });

    // Trigger OOB delivery by scanning again (PendingUpdates middleware)
    // Bounded to 15s to cover BnF timeout + Google Books fallback under CI load.
    await waitForDuplicateScanWindow(page); // #574: a re-scan, not a double read
    await scanField.fill(COVER_ISBN);
    await scanField.press("Enter");

    // Context banner should be visible with title info (cover or placeholder)
    const banner = page.locator("#context-banner");
    await expect(banner).not.toHaveClass(/hidden/, { timeout: 15000 });

    // Should show either a cover image or the placeholder SVG icon
    const coverOrPlaceholder = page.locator('#context-banner img[src*="/covers/"], #context-banner img[src*="/static/icons/"]');
    await expect(coverOrPlaceholder).toBeVisible({ timeout: 5000 });
  });

  // Story 21-6 (#713 item 3, Rule #23): both tests below used to click the
  // library's first row behind `count() > 0` — someone else's title, or no
  // check at all. Each now opens its own title.
  test("title detail page shows an uploaded cover", async ({ page }) => {
    const id = await scanTitleWithMetadata(page, specIsbn("CI", UPLOADED_COVER_BASE + vcodeSlot()));
    await uploadCoverByHand(page, id);
    await page.goto(`/title/${id}`);
    const cover = page.locator(`img[src*="/covers/${id}.jpg"]`).first();
    await expect(cover).toBeVisible({ timeout: 5000 });
    await expect
      .poll(() => cover.evaluate((el) => (el as HTMLImageElement).naturalWidth))
      .toBeGreaterThan(0);
  });

  // Story 22-8 (#773): the cover's alt text is in the reader's language —
  // anonymous visitors (fresh contexts, no login) read "Cover of …" with
  // an English browser and "Couverture de …" with a French one.
  test("the cover's alt text is in the reader's language", async ({ page, browser }) => {
    const id = await scanTitleWithMetadata(page, specIsbn("CI", ALT_TEXT_BASE + vcodeSlot()));
    await uploadCoverByHand(page, id);
    await page.goto(`/title/${id}`);
    const own = page.locator(`img[src*="/covers/${id}.jpg"]`).first();
    await expect(own).toHaveAttribute("alt", /^(Cover of|Couverture de) .+/);

    // The context's `locale` sets its Accept-Language (an `extraHTTPHeaders`
    // value is overridden by the project's locale).
    for (const [locale, alt] of [["en-US", /^Cover of .+/], ["fr-FR", /^Couverture de .+/]] as const) {
      const ctx = await browser.newContext({ locale });
      try {
        const visitor = await ctx.newPage();
        await visitor.goto(`/title/${id}`);
        const cover = visitor.locator(`img[src*="/covers/${id}.jpg"]`).first();
        await expect(cover).toHaveAttribute("alt", alt);
      } finally {
        await ctx.close();
      }
    }
  });

  test("title without cover shows placeholder SVG", async ({ page }) => {
    // Scan an ISBN that won't have a cover from mock server
    await page.goto("/catalog");
    const scanField = page.locator("[data-mybibli-scan-field]");
    // Synthetic metadata — no cover; one ISBN per attempt (#713 item 5).
    await scanField.fill(specIsbn("CI", NO_COVER_BASE + vcodeSlot()));
    await scanField.press("Enter");
    const id = await titleIdFromSkeleton(page);

    await page.goto(`/title/${id}`);
    await expect(page.locator('main [role="img"]').filter({ has: page.locator('img[src^="/static/icons/"]') }).first())
      .toHaveAttribute("aria-label", NO_COVER);
  });
});
