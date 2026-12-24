/**
 * Story 22-7 (#789 part 2, D8) — create a missing series from the title
 * page's series field: "Create series “…”" opens the "New series" modal,
 * Confirm creates it and fills the field, and the title is assigned.
 *
 * Spec ID "SN" for ISBNs. Every series name carries a per-run stamp;
 * assertions read only those rows (Rule #23).
 */
import { test, expect, type Page } from "@playwright/test";
import { loginAs } from "../../helpers/auth";
import { specIsbn } from "../../helpers/isbn";
import { titleIdFromSkeleton } from "../../helpers/catalog";
import { confirmModal, MODAL_DIALOG } from "../../helpers/modal";
import { expectHtmxProcessed } from "../../helpers/htmx";

async function scanTitle(page: Page, isbn: string): Promise<number> {
  await page.goto("/catalog");
  const scanField = page.locator("#scan-field");
  await scanField.fill(isbn);
  await scanField.press("Enter");
  return Number(await titleIdFromSkeleton(page));
}

async function createSeries(page: Page, name: string): Promise<void> {
  const csrf = await page
    .locator('meta[name="csrf-token"]')
    .getAttribute("content");
  const resp = await page.request.post("/series", {
    form: { _csrf_token: csrf ?? "", name, series_type: "open" },
    maxRedirects: 0,
  });
  expect(resp.status(), `create series ${name}`).toBe(303);
}

const CREATE_OPTION = /^(Create series|Créer la série) /;

test.describe("Story 22-7 — create a series from the title page", () => {
  test.beforeEach(async ({ page }) => {
    await page.context().clearCookies();
    await loginAs(page, "librarian");
  });

  test("a new series is created in the modal, chosen in the field, and the title assigned to it", async ({
    page,
  }) => {
    const name = `SN-${Date.now()} Nouvelle série`;
    const titleId = await scanTitle(page, specIsbn("SN", 1));
    await page.goto(`/title/${titleId}`);

    const field = page.locator("#assign-series");
    await field.click();
    await field.pressSequentially(name);
    const create = page
      .locator("#assign-series-listbox")
      .getByRole("option", { name: CREATE_OPTION });
    await expect(create).toBeVisible({ timeout: 10000 });
    await expect(create).toContainText(name);
    await expect(page.locator("#assign-series-status")).toHaveText(
      /No series matches|Aucune série ne correspond/,
    );

    // Keyboard: the create option is the only one.
    await field.press("ArrowDown");
    await expect(create).toHaveAttribute("aria-selected", "true");
    await field.press("Enter");

    const dialog = page.locator(MODAL_DIALOG);
    await expect(dialog).toBeVisible();
    const nameInput = dialog.locator("#series-name");
    await expect(nameInput).toHaveValue(name);
    await expect(nameInput).toBeFocused();
    await expectHtmxProcessed(dialog.locator("#series-type"));
    await dialog.locator("#series-type").selectOption("closed");
    await expect(dialog.locator("#series-total")).toBeVisible();
    await dialog.locator("#series-total").fill("5");
    await confirmModal(page);

    await expect(dialog).toHaveCount(0);
    await expect(field).toHaveValue(name);
    await expect(page.locator("#assign-series-id")).not.toHaveValue("");
    await expect(page.locator("#assign-position")).toBeFocused();
    await expect(page.locator("#feedback-list .feedback-entry").filter({ hasText: name })).toBeVisible();

    await page.locator("#assign-position").fill("2");
    await page.locator("#assign-series-submit").click();
    const seriesLink = page.locator(`a[href^="/series/"]`, { hasText: name });
    await expect(seriesLink).toBeVisible();
    await seriesLink.click();
    await expect(page.locator("h1")).toContainText(name);
    await expect(page.locator(`a[href="/title/${titleId}"]`).first()).toBeVisible();
  });

  test("a taken name is refused under the field in the modal; Cancel gives the focus back to the series field", async ({
    page,
  }) => {
    const stamp = Date.now();
    const taken = `SN-${stamp} Taken`;
    await page.goto("/series");
    await createSeries(page, taken);
    const titleId = await scanTitle(page, specIsbn("SN", 2));
    await page.goto(`/title/${titleId}`);

    const field = page.locator("#assign-series");
    await field.click();
    await field.pressSequentially(`SN-${stamp} Tak`);
    const listbox = page.locator("#assign-series-listbox");
    await expect(listbox.getByRole("option", { name: taken, exact: true })).toBeVisible({
      timeout: 10000,
    });
    // The create option follows the partial match (D-22-7-1).
    await listbox.getByRole("option", { name: CREATE_OPTION }).click();

    const dialog = page.locator(MODAL_DIALOG);
    const nameInput = dialog.locator("#series-name");
    await expect(nameInput).toHaveValue(`SN-${stamp} Tak`);
    await expectHtmxProcessed(nameInput);
    await nameInput.fill(`sn-${stamp} TAKEN`);
    await dialog.locator("#series-description").fill("kept text");
    await confirmModal(page);

    const refusal = dialog.locator("#series-name-error");
    await expect(refusal).toBeVisible();
    await expect(refusal).toContainText(`sn-${stamp} TAKEN`);
    await expect(dialog.locator("#series-name")).toHaveValue(`sn-${stamp} TAKEN`);
    await expect(dialog.locator("#series-name")).toHaveAttribute("aria-invalid", "true");
    await expect(dialog.locator("#series-name")).toBeFocused();
    await expect(dialog.locator("#series-description")).toHaveValue("kept text");

    await expectHtmxProcessed(dialog.locator("[data-modal-cancel]"));
    await dialog.locator("[data-modal-cancel]").click();
    await expect(dialog).toHaveCount(0);
    await expect(field).toBeFocused();
    await expect(page.locator("#assign-series-id")).toHaveValue("");

    // Escape closes it the same way (AC6).
    await field.fill(`SN-${stamp} Esc`);
    const createAgain = listbox.getByRole("option", { name: CREATE_OPTION });
    await expect(createAgain).toBeVisible({ timeout: 10000 });
    await createAgain.click();
    await expect(dialog.locator("#series-name")).toBeFocused();
    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);
    await expect(field).toBeFocused();
    // The field was a modal trigger for that opening only: another modal
    // of the page (the cover upload, opened from its own button) never
    // sends the focus back to the series field when it closes (Rule #21).
    await expect(field).not.toHaveAttribute("data-modal-trigger", /.*/);
    await field.click();
    const coverButton = page.locator('button[hx-get$="/cover/upload-modal"]').first();
    await expectHtmxProcessed(coverButton);
    await coverButton.click();
    await expect(dialog).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);
    await expect(field).not.toBeFocused();
  });

  test("an exact name, case and accents ignored, offers no creation", async ({ page }) => {
    const stamp = Date.now();
    const name = `SN-${stamp} Élan`;
    await page.goto("/series");
    await createSeries(page, name);
    const titleId = await scanTitle(page, specIsbn("SN", 3));
    await page.goto(`/title/${titleId}`);

    const field = page.locator("#assign-series");
    await field.click();
    await field.pressSequentially(`sn-${stamp} elan`);
    const listbox = page.locator("#assign-series-listbox");
    await expect(listbox.getByRole("option", { name, exact: true })).toBeVisible({
      timeout: 10000,
    });
    await expect(listbox.getByRole("option", { name: CREATE_OPTION })).toHaveCount(0);
  });
});
