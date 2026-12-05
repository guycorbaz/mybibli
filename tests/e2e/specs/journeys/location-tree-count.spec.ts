import { test, expect, Page } from "@playwright/test";
import { loginAs } from "../../helpers/auth";
import { specIsbn } from "../../helpers/isbn";
import { createLocation, freeLcodePair } from "../../helpers/locations";
import { scanTitleAndVolume } from "../../helpers/loans";
import { specVcode, vcodeSlot } from "../../helpers/vcode";

/**
 * Story 21-4 (#737, D6) — the volume count of a row of the /locations tree
 * reads in full, with a plural, in the request locale ("1 volume",
 * "2 volumes"; "2 Bände"), instead of a hard-coded "2 vol".
 *
 * Spec id "TC". Data (Rules #23, #24): two root locations of its own, L-codes
 * from bucket 9, 400–498 (`freeLcodePair`: free on the running stack; 21-3's
 * forms-on-form uses 600–798, epic20-smoke 800–998, location-description
 * 100–299); one title per volume, ISBNs and V-codes derived from the attempt
 * slot. The language comes from `?lang=` (render-only: the shared user's
 * stored language is never changed).
 */

/** Catalog a new title + volume, then shelve the volume on `lcode`. */
async function shelveNewVolume(
  page: Page,
  isbn: string,
  vcode: string,
  lcode: string,
  locationName: string,
): Promise<void> {
  await scanTitleAndVolume(page, isbn, vcode);
  const scanField = page.locator("#scan-field");
  await scanField.fill(lcode);
  await scanField.press("Enter");
  await expect(
    page.locator(".feedback-entry").filter({ hasText: locationName }).first(),
  ).toBeVisible({ timeout: 10000 });
}

/** The id of the location holding `lcode`, through `/scan`. */
async function locationId(page: Page, lcode: string): Promise<string> {
  await page.goto(`/scan?code=${lcode}`);
  await expect(page).toHaveURL(/\/location\/\d+$/);
  const id = page.url().match(/\/location\/(\d+)$/)?.[1];
  expect(id, `location id of ${lcode}`).toBeTruthy();
  return id!;
}

test.describe("Location tree volume count (story 21-4)", () => {
  test("the count reads in full, singular and plural, in English, French and German", async ({
    page,
  }) => {
    await loginAs(page);
    const slot = vcodeSlot();
    const run = `${Date.now() % 100000}`;
    const oneName = `TC-One-${run}`;
    const twoName = `TC-Two-${run}`;

    const [oneCode, twoCode] = await freeLcodePair(page, 9, 400, 498);
    await createLocation(page, oneName, oneCode);
    await createLocation(page, twoName, twoCode);

    await shelveNewVolume(page, specIsbn("TC", slot * 10), specVcode("TC", 0), oneCode, oneName);
    await shelveNewVolume(page, specIsbn("TC", slot * 10 + 1), specVcode("TC", 1), twoCode, twoName);
    await shelveNewVolume(page, specIsbn("TC", slot * 10 + 2), specVcode("TC", 2), twoCode, twoName);

    const oneId = await locationId(page, oneCode);
    const twoId = await locationId(page, twoCode);
    const countOf = (id: string) =>
      page.locator(`#tree-node-${id} > div [data-volume-count]`);

    const expected: ReadonlyArray<readonly [string, string, string]> = [
      ["en", "1 volume", "2 volumes"],
      ["fr", "1 volume", "2 volumes"],
      ["de", "1 Band", "2 Bände"],
    ];
    for (const [lang, one, two] of expected) {
      await page.goto(`/locations?lang=${lang}`);
      await expect(page.locator("html")).toHaveAttribute("lang", lang);
      await expect(countOf(oneId)).toHaveText(one);
      await expect(countOf(oneId)).toHaveAttribute("data-volume-count", "1");
      await expect(countOf(twoId)).toHaveText(two);
      await expect(countOf(twoId)).toHaveAttribute("data-volume-count", "2");
    }
  });

  // #761 sweep — the minimal error page of a direct navigation (CR #216)
  // reads its own words in the request locale: tab title and "Home" link.
  test("a missing title opened directly reads its error page in the request language", async ({
    page,
  }) => {
    await loginAs(page);
    const expected: ReadonlyArray<readonly [string, string, string]> = [
      ["en", "Error 404", "Home"],
      ["fr", "Erreur 404", "Accueil"],
    ];
    for (const [lang, title, home] of expected) {
      const response = await page.goto(`/title/2000000000?lang=${lang}`);
      expect(response?.status()).toBe(404);
      await expect(page.locator("html")).toHaveAttribute("lang", lang);
      await expect(page).toHaveTitle(title);
      await expect(page.getByRole("link", { name: home, exact: true })).toBeVisible();
    }
  });
});
