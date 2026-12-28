/**
 * #828 E2E — a magazine's barcode (977…).
 *
 * Real journey from a blank browser: loginAs(librarian) → the first issue is
 * created → the next scan of the same magazine asks which issue it is →
 * "another issue" creates it → scanned again, a known issue is opened.
 *
 * The ISSN is random: assertions only on rows this test creates (Rule #23).
 */
import { test, expect, type Page } from "@playwright/test";
import { loginAs } from "../../helpers/auth";
import { waitForDuplicateScanWindow } from "../../helpers/scanner";
import { titleIdFromSkeleton } from "../../helpers/catalog";

/** A magazine barcode: 977, a random 7-digit ISSN body, "00", check digit. */
function magazineBarcode(): string {
  let body = "977";
  while (body.length < 10) body += Math.floor(Math.random() * 10);
  body += "00";
  const sum = [...body].reduce((acc, c, i) => acc + Number(c) * (i % 2 === 0 ? 1 : 3), 0);
  return body + String((10 - (sum % 10)) % 10);
}

async function scan(page: Page, code: string) {
  await waitForDuplicateScanWindow(page, "#scan-field");
  const field = page.locator("#scan-field");
  await field.fill(code);
  await field.press("Enter");
}

test("a second issue of a magazine is asked about, never mistaken for the first", async ({ page }) => {
  await page.context().clearCookies();
  await loginAs(page, "librarian");
  await page.goto("/catalog");
  const code = magazineBarcode();
  const question = page.locator("[data-issue-question]");

  await scan(page, code);
  const first = await titleIdFromSkeleton(page);
  await expect(question).toHaveCount(0);

  await scan(page, code);
  await expect(question).toBeVisible();
  await expect(question.locator("button")).toHaveCount(2);
  await question.getByRole("button", { name: /Another issue|Un autre numéro/ }).click();
  await expect(question).toHaveCount(0);
  // The keyboard goes back to the scan field: the next scan is not lost.
  await expect(page.locator("#scan-field")).toBeFocused();

  // Both issues are offered now; the first one is opened, not created again.
  await scan(page, code);
  await expect(question.locator("button")).toHaveCount(3);
  await question.locator(`button[hx-vals*='"title_id":${first}}']`).click();
  await expect(question).toHaveCount(0);
  await expect(page.locator("#feedback-list")).toContainText(
    /already in your catalog|déjà dans votre catalogue/,
  );
  await scan(page, code);
  await expect(question.locator("button")).toHaveCount(3);

  // The name comes from the BnF's ISSN index (the mock's ISBN index, as the
  // real one, does not know an ISSN).
  await expect(async () => {
    await page.goto(`/title/${first}`);
    await expect(page.locator("h1")).toContainText(`Test Title ${code.slice(3, 10)}`);
  }).toPass({ timeout: 30000 });
});

test("the result of the lookup replaces the waiting line at a later scan", async ({ page }) => {
  await page.context().clearCookies();
  await loginAs(page, "librarian");
  await page.goto("/catalog");
  const code = magazineBarcode();
  await scan(page, code);
  const id = await titleIdFromSkeleton(page);

  // The lookup runs in the background: scan again until it has ended. The
  // same magazine only brings its question back, nothing is created.
  await expect(async () => {
    await scan(page, code);
    await expect(page.locator(`#feedback-entry-${id}`)).toContainText(
      /(Metadata found|Métadonnées trouvées).*Test Title/,
      { timeout: 3000 },
    );
  }).toPass({ timeout: 30000 });
});
