import { expect, type Page } from "@playwright/test";

/**
 * Story 22-6 (#789) — choose a series in the title page's series field
 * (`#assign-series`, a combobox fed by `GET /series/search`): type its
 * full name, click its option, and wait until the hidden id is set.
 *
 * The name is typed whole, so the series sits among the prefix matches
 * (first in the list); specs give their series unique names (Rule #23).
 */
export async function chooseSeries(page: Page, name: string): Promise<void> {
  const field = page.locator("#assign-series");
  await field.fill(name);
  const option = page
    .locator("#assign-series-listbox")
    .getByRole("option", { name, exact: true });
  await expect(option).toBeVisible({ timeout: 10000 });
  await option.click();
  await expect(field).toHaveValue(name);
  await expect(page.locator("#assign-series-id")).not.toHaveValue("");
}
