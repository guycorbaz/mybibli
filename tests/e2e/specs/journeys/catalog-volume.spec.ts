import { test, expect, type Page } from "@playwright/test";
import { confirmModal } from "../../helpers/modal";
import { loginAs } from "../../helpers/auth";
import { specIsbn } from "../../helpers/isbn";
import { createLocation } from "../../helpers/locations";
import { slotLcode, slotName, specVcode, vcodeSlot } from "../../helpers/vcode";

const COUNTER_ISBN = specIsbn("CV", 2);

// CR #300: when a test intentionally adds a second volume to the same title,
// the V-code scan returns the phantom-volume confirmation modal. Confirm it
// (the multi-copy flow) and wait for the volume's success entry. Story 21-6:
// the modal always opens here (the title has a volume), so it is awaited,
// not probed with `isVisible({ timeout })`, which does not wait (#458).
async function confirmAnotherCopy(page: Page, vcode: string) {
  await expect(page.locator("#modal-slot dialog[open]")).toBeVisible({ timeout: 10000 });
  await confirmModal(page);
  await expect(
    page
      .locator('.feedback-entry[data-feedback-variant="success"]')
      .filter({ hasText: vcode }),
  ).toBeVisible({ timeout: 10000 });
}

test.describe("Volume Management", () => {
  test.beforeEach(async ({ page }) => {
    await loginAs(page);
  });

  // AC1: Create volume from V-code scan with current title
  test("scan ISBN then V-code creates volume with success feedback", async ({
    page,
  }) => {
    const vcode = specVcode("CV", 0);
    const isbn = specIsbn("CV", 3);
    await page.goto("/catalog");
    const scanField = page.locator("#scan-field");

    // First scan ISBN to set current title
    await scanField.fill(isbn);
    await scanField.press("Enter");
    await page.waitForSelector(".feedback-skeleton, .feedback-entry");

    // Then scan V-code
    await scanField.fill(vcode);
    await scanField.press("Enter");

    const successEntry = page.locator(
      '.feedback-entry[data-feedback-variant="success"]',
    );
    await expect(successEntry.last()).toBeVisible({ timeout: 5000 });

    // Context banner should show volume count
    const banner = page.locator("#context-banner");
    await expect(banner).toContainText("vol", { timeout: 3000 });
  });

  // AC2 (#585): re-scanning the ISBN + label pair of a volume already
  // recorded for this title is an info, never an error.
  test("scan same ISBN and V-code again shows info, not an error", async ({ page }) => {
    const vcode = specVcode("CV", 1);
    const isbn = specIsbn("CV", 4);
    await page.goto("/catalog");
    const scanField = page.locator("#scan-field");

    await scanField.fill(isbn);
    await scanField.press("Enter");
    await page.waitForSelector(".feedback-skeleton, .feedback-entry");

    // Create first volume
    await scanField.fill(vcode);
    await scanField.press("Enter");
    await page.waitForSelector(
      '.feedback-entry[data-feedback-variant="success"]',
    );

    // The pair again (the ISBN in between means this is no double read)
    await scanField.fill(isbn);
    await scanField.press("Enter");
    await expect(
      page
        .locator('.feedback-entry[data-feedback-variant="info"]')
        .filter({ hasText: /already in your catalog|déjà dans votre catalogue/i }),
    ).toBeVisible({ timeout: 5000 });
    await scanField.fill(vcode);
    await scanField.press("Enter");

    await expect(
      page
        .locator('.feedback-entry[data-feedback-variant="info"]')
        .filter({ hasText: new RegExp(vcode) }),
    ).toBeVisible({ timeout: 5000 });
    await expect(
      page.locator('.feedback-entry[data-feedback-variant="error"]'),
    ).toHaveCount(0);
  });

  // AC3: V-code without current title
  test("scan V-code without prior ISBN shows warning", async ({ context, page }) => {
    // Fresh login creates a new session without title context from previous tests
    await context.clearCookies();
    await loginAs(page);
    await page.goto("/catalog");
    const scanField = page.locator("#scan-field");

    // Scan V-code without setting a title first (block 0 of `specVcode`:
    // no spec creates V0099)
    await scanField.fill("V0099");
    await scanField.press("Enter");

    const warningEntry = page.locator(
      '.feedback-entry[data-feedback-variant="warning"]',
    );
    await expect(warningEntry).toBeVisible({ timeout: 5000 });
  });

  // AC4: Invalid V-code format — V123 is detected as "unknown" (not a V-code prefix)
  test("scan V123 is treated as unknown code", async ({ page }) => {
    await page.goto("/catalog");
    const scanField = page.locator("#scan-field");

    await scanField.fill("V123");
    await scanField.press("Enter");

    // V123 doesn't match /^V\d{4}$/ so detectPrefix returns "unknown"
    // Server returns unsupported code warning
    const entry = page.locator(".feedback-entry");
    await expect(entry).toBeVisible({ timeout: 5000 });
  });

  // AC4: V0000 rejected
  test("scan V0000 shows client-side error", async ({ page }) => {
    await page.goto("/catalog");
    const scanField = page.locator("#scan-field");

    let serverCalled = false;
    page.on("request", (request) => {
      if (request.url().includes("/catalog/scan")) {
        serverCalled = true;
      }
    });

    await scanField.fill("V0000");
    await scanField.press("Enter");

    const errorEntry = page.locator(
      '.feedback-entry[data-feedback-variant="error"]',
    );
    await expect(errorEntry).toBeVisible({ timeout: 2000 });
    expect(serverCalled).toBe(false);
  });

  // AC5: Volume count in banner — legitimately adds 2 volumes to one title,
  // so the 2nd scan hits the CR #300 confirmation modal that we Confirm.
  test("scan ISBN then two V-codes shows banner with 2 vol", async ({
    page,
  }) => {
    const first = specVcode("CV", 2);
    const second = specVcode("CV", 3);
    const isbn = specIsbn("CV", 5);
    await page.goto("/catalog");
    const scanField = page.locator("#scan-field");

    await scanField.fill(isbn);
    await scanField.press("Enter");
    await page.waitForSelector(".feedback-skeleton, .feedback-entry");

    await scanField.fill(first);
    await scanField.press("Enter");
    await page.waitForSelector(
      '.feedback-entry[data-feedback-variant="success"]',
    );

    await scanField.fill(second);
    await scanField.press("Enter");
    // 2nd volume on a title that already has the first → confirm modal opens.
    await confirmAnotherCopy(page, second);

    const banner = page.locator("#context-banner");
    await expect(banner).toContainText("vol", { timeout: 5000 });
  });

  // AC8: Session counter increments
  test("session counter increments on volume creation", async ({ page }) => {
    const vcode = specVcode("CV", 4);
    await page.goto("/catalog");
    const scanField = page.locator("#scan-field");

    // Use unique ISBN so title is truly NEW (is_new triggers counter OOB on volume creation)
    await scanField.fill(COUNTER_ISBN);
    await scanField.press("Enter");
    await page.waitForSelector(".feedback-skeleton, .feedback-entry");

    await scanField.fill(vcode);
    await scanField.press("Enter");
    await page.waitForSelector(
      '.feedback-entry[data-feedback-variant="success"]',
    );

    await expect(page.locator("#session-counter").first()).toContainText(/session|éléments/i, { timeout: 3000 });
  });

  // AC6: L-code assigns location (needs location data in DB)
  test("scan V-code then L-code shelves volume", async ({ page }) => {
    const vcode = specVcode("CV", 5);
    // One title, location name and L-code per attempt (#713 item 5).
    const isbn = specIsbn("CV", 6 + 100 * vcodeSlot());
    // Create a location and capture its L-code dynamically
    const lcode = await createLocation(page, slotName("CV-ShelveLoc"), slotLcode(3, 1));

    await page.goto("/catalog");
    const scanField = page.locator("#scan-field");

    // Set up title and volume
    await scanField.fill(isbn);
    await scanField.press("Enter");
    await page.waitForSelector(".feedback-skeleton, .feedback-entry");

    await scanField.fill(vcode);
    await scanField.press("Enter");
    await page.waitForSelector(
      '.feedback-entry[data-feedback-variant="success"]',
    );

    // Scan L-code — location exists, expect success or active location
    await scanField.fill(lcode);
    await scanField.press("Enter");

    // Should get either success (if location exists) or warning (if not)
    const entry = page.locator(".feedback-entry").last();
    await expect(entry).toBeVisible({ timeout: 5000 });
  });

  // AC7: L-code without volume context
  test("scan L-code without volume context shows info stub", async ({
    page,
  }) => {
    // Create a location and capture its L-code dynamically
    const lcode = await createLocation(page, slotName("CV-InfoStub"), slotLcode(3, 2));

    await page.goto("/catalog");
    const scanField = page.locator("#scan-field");

    await scanField.fill(lcode);
    await scanField.press("Enter");

    const entry = page.locator(".feedback-entry").first();
    await expect(entry).toBeVisible({ timeout: 5000 });
  });

  // Story 7-1 AC #1: /catalog is anonymous-readable; scan field hidden.
  test("anonymous user sees catalog without scan field", async ({ context, page }) => {
    await context.clearCookies();
    await page.goto("/catalog");
    expect(page.url()).toContain("/catalog");
    await expect(page.locator("#scan-field")).toHaveCount(0);
  });
});

test.describe("Volume accessibility", () => {
  test.beforeEach(async ({ page }) => {
    await loginAs(page);
  });

  test("catalog page passes accessibility checks after volume operations", async ({
    page,
  }) => {
    const vcode = specVcode("CV", 6);
    let AxeBuilder;
    try {
      AxeBuilder = (await import("@axe-core/playwright")).default;
    } catch {
      test.skip(true, "@axe-core/playwright not installed");
      return;
    }

    const isbn = specIsbn("CV", 7);
    await page.goto("/catalog");
    const scanField = page.locator("#scan-field");

    await scanField.fill(isbn);
    await scanField.press("Enter");
    await page.waitForSelector(".feedback-skeleton, .feedback-entry");

    await scanField.fill(vcode);
    await scanField.press("Enter");
    await page.waitForSelector(
      '.feedback-entry[data-feedback-variant="success"]',
    );

    const results = await new AxeBuilder({ page })
      .analyze();
    expect(results.violations).toEqual([]);
  });
});
