/**
 * #826 — comfort on a phone, on a touch screen 390 px wide: controls a finger
 * can hit, fields one can see, no zoom when a field takes the focus, and no
 * keyboard hint. #509 — on a viewport too low, the top bar scrolls away.
 *
 * Spec ID "PW".
 */
import { test, expect, type Locator, type Page } from "@playwright/test";
import { loginAs } from "../../helpers/auth";
import { uploadCoverByHand } from "../../helpers/catalog";
import { specIsbn } from "../../helpers/isbn";
import { creditOnNewTitle } from "../../helpers/merge";
import { vcodeSlot } from "../../helpers/vcode";

/** WCAG 2.2, 2.5.8: the smallest side of a target. */
const MIN_TARGET = 24;

test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

async function expectTouchable(locator: Locator, name: string): Promise<void> {
  await expect(locator, name).toBeVisible();
  const box = (await locator.boundingBox())!;
  expect(box.height, `${name}: height`).toBeGreaterThanOrEqual(MIN_TARGET);
  expect(box.width, `${name}: width`).toBeGreaterThanOrEqual(MIN_TARGET);
}

async function expectBordered(locator: Locator, name: string): Promise<void> {
  const border = await locator.evaluate((el) => {
    const s = getComputedStyle(el);
    return { width: parseFloat(s.borderTopWidth), style: s.borderTopStyle };
  });
  expect(border.width, `${name}: border`).toBeGreaterThanOrEqual(1);
  expect(border.style, `${name}: border`).toBe("solid");
}

/** Safari on iOS zooms the page on a field whose text is under 16 px. */
async function expectNoSmallField(page: Page, name: string): Promise<void> {
  const small = await page.evaluate(() =>
    [...document.querySelectorAll<HTMLElement>("input, select, textarea")]
      .filter((el) => !["hidden", "checkbox", "radio", "submit"].includes((el as HTMLInputElement).type))
      .filter((el) => parseFloat(getComputedStyle(el).fontSize) < 16)
      .map((el) => el.id || el.outerHTML.slice(0, 80)),
  );
  expect(small, `${name}: fields under 16 px`).toEqual([]);
}

async function expectNoSidewaysScroll(page: Page, name: string): Promise<void> {
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow, `${name}: sideways overflow`).toBeLessThanOrEqual(1);
}

test.describe("Comfort on a phone (#826)", () => {
  test.beforeEach(async ({ page }) => {
    await loginAs(page);
  });

  test("a title's page: targets, borders, text size", async ({ page }) => {
    const isbn = specIsbn("PW", 1 + vcodeSlot());
    const href = await creditOnNewTitle(page, isbn, `Phone PW ${vcodeSlot()}`);
    await uploadCoverByHand(page, href.split("/").pop()!);
    await page.goto(href);

    await expectTouchable(page.locator("#contributor-list form button").first(), "remove a contributor");
    await expectTouchable(page.locator(`button[hx-get="${href}/cover/upload-modal"]`), "upload a cover");
    await expectTouchable(page.locator("#assign-omnibus"), "omnibus checkbox");
    await expectTouchable(page.locator('label[for="assign-omnibus"] + span button'), "omnibus help");
    await expectBordered(page.locator("#assign-series"), "series");
    await expectBordered(page.locator("#assign-position"), "position");
    await expectNoSmallField(page, "title page");
    await expectNoSidewaysScroll(page, "title page");
  });

  test("home, loans and administration", async ({ page }) => {
    await page.goto("/");
    await expectTouchable(page.locator("#recent-additions-fold > summary"), "recent additions");
    await expectNoSmallField(page, "home");
    await expectNoSidewaysScroll(page, "home");
    // A touch screen usually has no keyboard.
    await expect(page.locator("[data-shortcuts-help-link]")).toBeHidden();

    await page.goto("/loans");
    await expectBordered(page.locator("#loan-scan-field"), "loan scan field");
    await expectNoSmallField(page, "loans");

    await page.goto("/admin");
    await expect(page.locator("#admin-tab-select")).toBeVisible();
    await expectNoSmallField(page, "administration");
    await expectNoSidewaysScroll(page, "administration");
  });

  test("the catalogue: the new-title button leaves the scan field alone", async ({ page }) => {
    await page.goto("/catalog");
    await page.locator("#scan-field").fill(specIsbn("PW", 50 + vcodeSlot()));
    await page.locator("#scan-field").press("Enter");
    await expectTouchable(page.locator("#context-banner a").first(), "current title");
    const gap = await page.evaluate(
      () =>
        document.getElementById("scan-field")!.getBoundingClientRect().top -
        document.getElementById("new-title-btn")!.getBoundingClientRect().bottom,
    );
    expect(gap, "gap under the button").toBeGreaterThanOrEqual(8);
    await expectNoSmallField(page, "catalogue");
  });

  test("the top bar stays on a tall screen and scrolls away on a low one (#509)", async ({ page }) => {
    await page.goto("/admin?tab=system");
    const bar = page.locator("header").first();
    const topAfterScroll = async () => {
      await page.evaluate(() => window.scrollTo(0, 300));
      await expect.poll(() => page.evaluate(() => window.scrollY)).toBeGreaterThan(200);
      return bar.evaluate((el) => el.getBoundingClientRect().top);
    };
    expect(await topAfterScroll()).toBe(0);
    await page.setViewportSize({ width: 844, height: 390 });
    expect(await topAfterScroll()).toBeLessThan(-100);
  });
});

test("with a mouse, the keyboard hint is shown", async ({ browser }) => {
  const context = await browser.newContext({ hasTouch: false, isMobile: false });
  const page = await context.newPage();
  await page.goto("/");
  await expect(page.locator("[data-shortcuts-help-link]")).toBeVisible();
  await context.close();
});
