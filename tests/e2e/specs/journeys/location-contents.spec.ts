import { test, expect, type Page } from "@playwright/test";
import { loginAs } from "../../helpers/auth";
import { locationIdByLcode } from "../../helpers/locations";
import { slotLcode, slotName } from "../../helpers/vcode";

/** `location.breadcrumb_label` (EN | FR). */
const LOCATION_PATH = /^(Location path|Chemin de l'emplacement)$/;

/** Create a root location from /locations; returns once the tree lists it. */
async function createRoot(page: Page, name: string, lcode: string): Promise<void> {
  await page.goto("/locations");
  await page.locator("summary").filter({ hasText: /add root|ajouter/i }).click();
  await page.locator("#new-name").fill(name);
  await page.locator("#new-lcode").fill(lcode);
  await page.locator("#add-root-submit").click();
  await expect(page).toHaveURL(/\/locations/, { timeout: 5000 });
  await expect(page.locator(`text=${name}`)).toBeVisible({ timeout: 5000 });
}

test.describe("Browse Shelf Contents (Story 2-3)", () => {
  test.beforeEach(async ({ page }) => {
    await loginAs(page);
  });

  // Story 21-6 (#713): one name and L-code per attempt (item 5), and the
  // location page reached by its L-code — the former `if (id)` branches
  // skipped every check when the edit link was not found (item 3).
  test("location detail shows breadcrumb and heading", async ({ page }) => {
    const name = slotName("LC-ContentTest");
    const lcode = slotLcode(4, 1);
    await createRoot(page, name, lcode);

    await locationIdByLcode(page, lcode);
    await expect(page.locator("h1")).toContainText(name);
    await expect(page.getByRole("navigation", { name: LOCATION_PATH })).toBeVisible();
  });

  test("empty location shows empty state message", async ({ page }) => {
    const name = slotName("LC-EmptyShelf");
    const lcode = slotLcode(4, 2);
    await createRoot(page, name, lcode);

    await locationIdByLcode(page, lcode);
    await expect(page.locator("h1")).toContainText(name);
    await expect(page.locator("main")).toContainText(
      /No volumes at this location|Aucun volume à cet emplacement/,
    );
  });
});
