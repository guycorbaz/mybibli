/**
 * Story 22-6 (#789 part 1) — the title page's series field searches as
 * one types (`GET /series/search`), and the contributor field shares the
 * same combobox (`static/js/autocomplete.js`).
 *
 * Spec ID "SJ" for ISBNs. Every series and contributor name carries a
 * per-run stamp; assertions read only those rows (Rule #23).
 */
import { test, expect, type Page } from "@playwright/test";
import { loginAs } from "../../helpers/auth";
import { specIsbn } from "../../helpers/isbn";
import { selectFirstRealOption, titleIdFromSkeleton } from "../../helpers/catalog";
import { expectHtmxProcessed } from "../../helpers/htmx";

async function createSeries(page: Page, name: string): Promise<void> {
  await page.goto("/series");
  const csrf = await page
    .locator('meta[name="csrf-token"]')
    .getAttribute("content");
  const resp = await page.request.post("/series", {
    form: { _csrf_token: csrf ?? "", name, series_type: "open" },
    maxRedirects: 0,
  });
  expect(resp.status(), `create series ${name}`).toBe(303);
}

async function scanTitle(page: Page, isbn: string): Promise<number> {
  await page.goto("/catalog");
  const scanField = page.locator("#scan-field");
  await scanField.fill(isbn);
  await scanField.press("Enter");
  return Number(await titleIdFromSkeleton(page));
}

test.describe("Story 22-6 — searchable series field", () => {
  test.beforeEach(async ({ page }) => {
    await page.context().clearCookies();
    await loginAs(page, "librarian");
  });

  test("part of a name, case and accents ignored, chosen with the keyboard, assigns the title", async ({
    page,
  }) => {
    const stamp = Date.now();
    const name = `Astérix SJ-${stamp} Combobox`;
    await createSeries(page, name);
    const titleId = await scanTitle(page, specIsbn("SJ", 1));
    expect(titleId).toBeGreaterThan(0);
    await page.goto(`/title/${titleId}`);

    const field = page.locator("#assign-series");
    await expect(field).toHaveAttribute("role", "combobox");
    await field.click();
    await field.pressSequentially(`asterix sj-${stamp}`);
    const listbox = page.locator("#assign-series-listbox");
    const option = listbox.getByRole("option", { name, exact: true });
    await expect(option).toBeVisible({ timeout: 10000 });
    await expect(field).toHaveAttribute("aria-expanded", "true");
    await expect(page.locator("#assign-series-status")).toHaveText(
      /^(1 series found|1 série trouvée)$/,
    );

    await field.press("ArrowDown");
    await expect(option).toHaveAttribute("aria-selected", "true");
    await expect(field).toHaveAttribute(
      "aria-activedescendant",
      (await option.getAttribute("id"))!,
    );
    await field.press("Enter");
    await expect(field).toHaveValue(name);
    await expect(listbox).toBeHidden();
    await expect(page).toHaveURL(new RegExp(`/title/${titleId}$`));
    await expect(page.locator("#assign-series-id")).not.toHaveValue("");

    await page.locator("#assign-position").fill("3");
    await page.locator("#assign-series-submit").click();
    await expect(
      page.locator(`a[href^="/series/"]:has-text("${name}")`),
    ).toBeVisible();
  });

  test("submitting without a series chosen from the list shows the hint next to the field", async ({
    page,
  }) => {
    const stamp = Date.now();
    await createSeries(page, `SJ-${stamp} Present`);
    const titleId = await scanTitle(page, specIsbn("SJ", 2));
    await page.goto(`/title/${titleId}`);

    const field = page.locator("#assign-series");
    await field.click();
    await field.pressSequentially(`SJ-${stamp} Missing`);
    await expect(page.locator("#assign-series-status")).toHaveText(
      /No series matches|Aucune série ne correspond/,
      { timeout: 10000 },
    );
    await page.locator("#assign-position").fill("1");
    await page.locator("#assign-series-submit").click();

    const hint = page.locator("#assign-series-error");
    await expect(hint).toBeVisible();
    await expect(hint).toHaveText(
      /^(Choose a series from the list\.|Choisissez une série dans la liste\.)$/,
    );
    await expect(field).toHaveAttribute("aria-invalid", "true");
    await expect(field).toHaveAttribute("aria-describedby", "assign-series-error");
    await expect(field).toBeFocused();
    await expect(page).toHaveURL(new RegExp(`/title/${titleId}$`));
    await expect(page.locator('a[href^="/series/"]', { hasText: `SJ-${stamp}` })).toHaveCount(0);

    // Typing again then choosing clears the hint.
    await field.fill(`SJ-${stamp} Pres`);
    const option = page
      .locator("#assign-series-listbox")
      .getByRole("option", { name: `SJ-${stamp} Present`, exact: true });
    await option.click();
    await expect(hint).toBeHidden();
    await expect(field).not.toHaveAttribute("aria-invalid", "true");
  });

  test("the contributor field shares the combobox: a match is chosen with the keyboard", async ({
    page,
  }) => {
    const contributor = `SJ Contributor ${Date.now()}`;
    await scanTitle(page, specIsbn("SJ", 3));

    const openForm = async () => {
      await page.evaluate(() => {
        htmx.ajax("GET", "/catalog/contributors/form", {
          target: "#contributor-form-container",
          swap: "innerHTML",
        });
      });
      const form = page.locator("#contributor-form-container form");
      await expectHtmxProcessed(form);
      return form;
    };

    // Create the contributor through the form.
    let form = await openForm();
    await form.locator("#contributor-name-input").fill(contributor);
    await selectFirstRealOption(form.locator("#contributor-role-select"));
    await form.locator('button[type="submit"]').click();
    await expect(page.locator(".feedback-entry").first()).toContainText(contributor, {
      timeout: 10000,
    });

    // Find it again by part of its name.
    form = await openForm();
    const input = form.locator("#contributor-name-input");
    await input.click();
    await input.pressSequentially(contributor.slice(3).toLowerCase());
    const option = page
      .locator("#contributor-autocomplete-dropdown")
      .getByRole("option", { name: contributor, exact: true });
    await expect(option).toBeVisible({ timeout: 10000 });
    await input.press("ArrowDown");
    await input.press("Enter");
    await expect(input).toHaveValue(contributor);
    await expect(page.locator("#contributor-autocomplete-dropdown")).toBeHidden();
    await expect(page.locator("#contributor-id-hidden")).not.toHaveValue("");
  });

  // Story 23-10 (#796) — a search field used to fall silent once the session
  // had expired; the login link must come back here, not to the JSON address.
  test("an expired session is said under each search field, and its link comes back", async ({ page }) => {
    const EXPIRED = /^(Your session has expired, so the search cannot run\. Log in again|Votre session a expiré : la recherche ne peut pas aboutir\. Se reconnecter)$/;

    async function expireAndSearch(inputId: string, text: string): Promise<void> {
      const input = page.locator(`#${inputId}`);
      const line = page.locator(`#${inputId}-session-expired`);
      await expect(line).toHaveCount(0);
      await page.context().clearCookies();
      await input.click();
      await input.pressSequentially(text);
      await expect(line).toHaveText(EXPIRED, { timeout: 10000 });
      // Said once, and the focus stays in the field.
      await input.pressSequentially("x");
      await expect(line).toHaveCount(1);
      await expect(input).toBeFocused();
      // No anonymous session is opened behind the user's back.
      expect((await page.context().cookies()).filter((c) => c.name === "session")).toHaveLength(0);
    }

    async function logInAgain(inputId: string, back: RegExp): Promise<void> {
      await page.locator(`#${inputId}-session-expired`).getByRole("link").click();
      await expect(page).toHaveURL(/\/login\?next=/);
      await page.fill("#username", "librarian");
      await page.fill("#password", process.env.TEST_LIBRARIAN_PASSWORD || "librarian");
      await page.click("#login-submit");
      await expect(page).toHaveURL(back, { timeout: 10000 });
    }

    const titleId = await scanTitle(page, specIsbn("SJ", 4));
    await page.evaluate(() => {
      htmx.ajax("GET", "/catalog/contributors/form", {
        target: "#contributor-form-container",
        swap: "innerHTML",
      });
    });
    await expectHtmxProcessed(page.locator("#contributor-form-container form"));
    await expireAndSearch("contributor-name-input", "someone");
    await logInAgain("contributor-name-input", /\/catalog$/);

    await page.goto(`/title/${titleId}`);
    await expireAndSearch("assign-series", "some series");
    await logInAgain("assign-series", new RegExp(`/title/${titleId}$`));

    await page.goto("/loans?sort=due&dir=asc");
    await page.locator("#loans-new-loan-toggle").click();
    await expireAndSearch("loan-borrower-search", "somebody");
    // Logged in again from another tab: the next search answers, the line leaves.
    const other = await page.context().newPage();
    await loginAs(other, "librarian");
    await other.close();
    await page.locator("#loan-borrower-search").pressSequentially("y");
    await expect(page.locator("#loan-borrower-search-session-expired")).toHaveCount(0, { timeout: 10000 });
    await page.context().clearCookies();
    await page.locator("#loan-borrower-search").pressSequentially("z");
    await logInAgain("loan-borrower-search", /\/loans\?sort=due&dir=asc$/);
  });
});
