/**
 * Story 21-8 E2E — the Lows of the epic 17 reviews, scan and forms.
 *
 * Real journeys from a blank browser (loginAs):
 * - a location created on /locations, its L-code scanned in lowercase on
 *   /catalog → that location is active (#661 item 1, D12); the duplicate-scan
 *   guard takes `v0042` then `V0042` for one code (#661 item 2);
 * - an ISBN with an `ISBN` prefix and a wrong check digit scanned on
 *   /catalog → the checksum message, not "code not recognized" (#669 item 8);
 * - the wish list's By ISBN field refused → `aria-invalid="true"`, cleared
 *   as soon as the field changes (#679 item 1);
 * - a wish-list lookup still in flight when the ISBN changes never shows
 *   its card (#679 item 10, review pass 1);
 * - the manual title form's UPC warning → emptied (and the field no longer
 *   invalid) when the media type changes (#679 item 3).
 *
 * Data: spec id `SF`; L-codes drawn in bucket 9, 500–598 (`freeLcodePair`,
 * no other spec uses that range); ISBNs from `specIsbn("SF", …)`; title and
 * location names carry the spec id. Assertions only on this spec's rows
 * (Rule #23). No V-code is created (the guard check is a pure function).
 */
import { test, expect, type Page } from "@playwright/test";
import { loginAs } from "../../helpers/auth";
import { specIsbn } from "../../helpers/isbn";
import { simulateScan } from "../../helpers/scanner";
import { expectHtmxProcessed } from "../../helpers/htmx";
import { createLocation, freeLcodePair } from "../../helpers/locations";

const CHECK_DIGIT = /check digit does not match|clé de contrôle ne correspond pas/i;
const NOT_RECOGNIZED = /not recognized|non reconnu/i;

function wrongCheckDigit(isbn: string): string {
  const last = Number(isbn.at(-1));
  return isbn.slice(0, -1) + String((last + 1) % 10);
}

/** `978-2-…` → `978-2-07-036024-6` style hyphenation (shape only). */
function hyphenated(isbn13: string): string {
  return `${isbn13.slice(0, 3)}-${isbn13.slice(3, 4)}-${isbn13.slice(4, 6)}-${isbn13.slice(6, 12)}-${isbn13.slice(12)}`;
}

/** `length` random digits, never starting like an ISBN or an ISSN prefix. */
function digits(length: number): string {
  let out = "5";
  while (out.length < length) out += Math.floor(Math.random() * 10);
  return out;
}

const PREVIEW_URL = "**/wishlist/preview-isbn";

/**
 * Holds the next wish-list preview lookups until `release()`: `started`
 * resolves once one reached the route. A request aborted by the page
 * meanwhile is let go quietly.
 */
async function holdPreview(page: Page) {
  let release!: () => void;
  const gate = new Promise<void>((r) => (release = r));
  let started!: () => void;
  const reached = new Promise<void>((r) => (started = r));
  await page.route(PREVIEW_URL, async (route) => {
    started();
    await gate;
    await route.continue().catch(() => undefined);
  });
  return { started: reached, release: async () => release() };
}

async function openTitleForm(page: Page, name: string) {
  await page.locator("#new-title-btn").click();
  const form = page.locator("#title-form-container form");
  await expectHtmxProcessed(form);
  await form.locator("#title-field").fill(name);
  await form.locator("#media-type-field").selectOption("book");
  await page.waitForSelector("#page-count-field", { timeout: 10000 });
  await form.locator("#genre-field").selectOption({ index: 1 });
  await form.locator("#language-field").fill("fr");
  return form;
}

test.describe("Story 21-8 — scan and forms Lows", () => {
  test("a lowercase L-code scanned on /catalog activates that location", async ({ page }) => {
    await page.context().clearCookies();
    await loginAs(page);
    const [code] = await freeLcodePair(page, 9, 500, 598);
    const name = `Shelf SF ${Date.now()}`;
    await createLocation(page, name, code);

    await page.goto("/catalog");
    await simulateScan(page, "#scan-field", code.toLowerCase());

    const entry = page.locator("#feedback-list .feedback-entry").filter({ hasText: name });
    await expect(entry.first()).toBeVisible({ timeout: 10000 });
    await expect(page.locator("#feedback-list")).not.toContainText(NOT_RECOGNIZED);
    await expect(page.locator("#guide-strip")).toContainText(name);

    // #661 item 2 — the guard compares codes case-blind.
    const duplicate = await page.evaluate(() => {
      const w = window as unknown as {
        mybibliIsDuplicateScan: (last: { code: string; at: number } | null, code: string, now: number) => boolean;
      };
      return [
        w.mybibliIsDuplicateScan({ code: "v0042", at: 1000 }, "V0042", 1500),
        w.mybibliIsDuplicateScan({ code: "l0042", at: 1000 }, "L0042", 1500),
        w.mybibliIsDuplicateScan({ code: "v0042", at: 1000 }, "V0043", 1500),
        w.mybibliIsDuplicateScan({ code: "v0042", at: 1000 }, "V0042", 2500),
      ];
    });
    expect(duplicate).toEqual([true, true, false, false]);
  });

  test("a prefixed ISBN with a wrong check digit gets the checksum message", async ({ page }) => {
    await loginAs(page, "librarian");
    await page.goto("/catalog");

    const typed = `ISBN ${hyphenated(wrongCheckDigit(specIsbn("SF", 1)))}`;
    await simulateScan(page, "#scan-field", typed);

    const entry = page.locator("#feedback-list .feedback-entry").filter({ hasText: CHECK_DIGIT });
    await expect(entry.first()).toBeVisible({ timeout: 10000 });
    await expect(page.locator("#feedback-list")).not.toContainText(NOT_RECOGNIZED);
  });

  test("a refused field is marked invalid until the refusal goes", async ({ page }) => {
    await loginAs(page, "librarian");
    await page.goto("/wishlist/new");

    const field = page.locator("#isbn-input");
    const error = page.locator("#isbn-input-error");
    await expectHtmxProcessed(page.locator("#wishlist-isbn-form"));
    await expect(field).not.toHaveAttribute("aria-invalid", /.*/);

    const typo = wrongCheckDigit(specIsbn("SF", 2));
    await field.fill(typo);
    await field.press("Enter");
    await expect(error).toContainText(CHECK_DIGIT, { timeout: 10000 });
    await expect(field).toHaveAttribute("aria-invalid", "true");
    await expect(field).toBeFocused();

    // The same refusal again (#679 item 2): the slot is empty while the
    // request is in flight — held here by a route —, then filled again.
    const held = await holdPreview(page);
    await field.press("Enter");
    await held.started;
    await expect(error).toBeEmpty();
    await expect(field).not.toHaveAttribute("aria-invalid", /.*/);
    await held.release();
    await expect(error).toContainText(CHECK_DIGIT, { timeout: 10000 });
    await expect(field).toHaveAttribute("aria-invalid", "true");
    await page.unroute(PREVIEW_URL);

    // Typing removes the refusal and the invalid mark.
    await field.press("Backspace");
    await expect(error).toBeEmpty();
    await expect(field).not.toHaveAttribute("aria-invalid", /.*/);
    await expect(field).toBeFocused();
  });

  test("a lookup still in flight when the ISBN changes never shows its card", async ({ page }) => {
    await loginAs(page, "librarian");
    await page.goto("/wishlist/new");
    const form = page.locator("#wishlist-isbn-form");
    await expectHtmxProcessed(form);
    const field = page.locator("#isbn-input");
    const preview = page.locator("#wishlist-preview");
    const first = specIsbn("SF", 3);
    const second = specIsbn("SF", 4);

    const held = await holdPreview(page);
    const settled = page.waitForEvent("requestfinished", (r) => r.url().includes("/wishlist/preview-isbn"))
      .then(() => "finished")
      .catch(() => "gone");
    const failed = page.waitForEvent("requestfailed", (r) => r.url().includes("/wishlist/preview-isbn"))
      .then(() => "failed")
      .catch(() => "gone");
    await field.fill(first);
    await field.press("Enter");
    await held.started;
    // Typed over while the first lookup is held: it must never land.
    await field.fill(second);
    await held.release();
    await Promise.race([settled, failed]);
    // `hx-disabled-elt` frees the button only once the request has ended —
    // after any swap — so the check below cannot run before a stale card lands.
    await expect(form.locator('button[type="submit"]')).toBeEnabled();
    await expect(preview).not.toContainText(first);
    await page.unroute(PREVIEW_URL);

    // The form still works: the new ISBN previews.
    await field.press("Enter");
    await expect(preview).toContainText(second, { timeout: 15000 });
    await expect(preview).not.toContainText(first);
  });

  test("a media-type change empties the UPC warning", async ({ page }) => {
    await loginAs(page, "librarian");
    await page.goto("/catalog");

    const form = await openTitleForm(page, `Media change SF ${Date.now()}`);
    const upc = form.locator("#upc-field");
    const slot = page.locator("#upc-field-warning");
    await upc.fill(digits(9));
    await upc.press("Enter");
    await expect(slot.locator("[data-code-warning]")).toBeVisible({ timeout: 10000 });
    await expect(upc).toHaveAttribute("aria-invalid", "true");

    await form.locator("#media-type-field").selectOption("cd");
    await expect(slot).toBeEmpty();
    await expect(upc).not.toHaveAttribute("aria-invalid", /.*/);
  });
});
