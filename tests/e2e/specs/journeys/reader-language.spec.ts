/**
 * Story 23-2 (#818, #800) — a German reader reads German: the volume page's
 * labels, a refusal built below the handlers, the fields JavaScript builds
 * and an error naming a record that is gone.
 *
 * The `lang` cookie of this context sets the language: the seeded users'
 * stored language, shared with the other specs, is not touched.
 */
import { test, expect, type Page } from "@playwright/test";
import { loginAs } from "../../helpers/auth";
import { selectFirstRealOption } from "../../helpers/catalog";
import { expectHtmxProcessed } from "../../helpers/htmx";
import { specIsbn } from "../../helpers/isbn";
import { scanTitleAndVolume } from "../../helpers/loans";
import { specVcode } from "../../helpers/vcode";

/** From here on, this browser context reads German. */
async function readGerman(page: Page) {
  await page.context().addCookies([{ name: "lang", value: "de", url: new URL(page.url()).origin }]);
}

async function csrfToken(page: Page): Promise<string> {
  return (await page.locator('meta[name="csrf-token"]').getAttribute("content"))!;
}

test.describe("Every text in the reader's language (story 23-2)", () => {
  test("a volume page and its edit form are read in German", async ({ page }) => {
    await loginAs(page, "librarian");
    const vcode = specVcode("RL", 1);
    await scanTitleAndVolume(page, specIsbn("RL", 1), vcode);
    await readGerman(page);

    await page.goto(`/scan?code=${vcode}`);
    await page.waitForURL(/\/volume\/\d+/);
    const main = page.locator("main");
    for (const label of ["Etikett:", "Zustand:", "Ausgabe:", "Standort:"]) {
      await expect(main).toContainText(label);
    }
    await expect(main).not.toContainText(/Label:|Condition:|Edition:|Location:/);
    await expect(page.locator("#sidebar")).toHaveAttribute("aria-label", "Hauptnavigation");

    await page.goto(`${page.url().split("?")[0]}/edit`);
    await expect(page.locator("#edition")).toHaveAttribute("placeholder", /Taschenbuch/);
    await expect(main).toContainText("Zurück");
  });

  test("a contributor refusal is read in German", async ({ page }) => {
    await loginAs(page, "librarian");
    await scanTitleAndVolume(page, specIsbn("RL", 2), specVcode("RL", 2));
    await page.goto(`/scan?code=${specVcode("RL", 2)}`);
    await page.waitForURL(/\/volume\/\d+/);
    const titleHref = (await page.locator('#volume-title-row a[href^="/title/"]').getAttribute("href"))!;
    await readGerman(page);

    await page.goto(titleHref);
    const name = `RL Doppelt ${Date.now()}`;
    const titleId = titleHref.match(/\d+/)![0];
    const add = async () => {
      await page.locator(`button[hx-get="/title/${titleId}/contributor-form"]`).click();
      const form = page.locator("#contributor-form-slot form");
      await expectHtmxProcessed(form);
      await form.locator("#contributor-name-input").fill(name);
      await selectFirstRealOption(form.locator("#contributor-role-select"));
      const answer = page.waitForResponse("**/catalog/contributors/add");
      await form.locator('button[type="submit"]').click();
      return answer;
    };
    expect((await add()).ok()).toBe(true);
    await page.goto(titleHref);
    await add();
    await expect(page.locator(".feedback-entry", { hasText: name }).last()).toContainText("ist bereits");
  });

  test("inline editing and a record that is gone are read in German", async ({ page }) => {
    await loginAs(page, "admin");
    await readGerman(page);
    await page.goto("/admin?tab=reference_data");

    const name = page.locator('#admin-ref-genres-list [data-action="inline-form-edit"]').first();
    await name.click();
    const form = page.locator("form[data-inline-edit-form]");
    await expect(form.locator('button[type="submit"]')).toHaveText("Speichern");
    await expect(form.locator('[data-action="inline-form-edit-cancel"]')).toHaveText("Abbrechen");
    await form.locator('[data-action="inline-form-edit-cancel"]').click();

    // No genre has this id: the answer names nothing technical.
    const gone = await page.request.post("/admin/reference-data/genres/999999999/rename", {
      form: { _csrf_token: await csrfToken(page), name: "RL", version: "1" },
      headers: { "HX-Request": "true" },
    });
    const body = await gone.text();
    expect(gone.ok()).toBe(false);
    expect(body).toMatch(/Wir konnten nicht finden|Laden Sie die Seite neu/);
    expect(body).not.toMatch(/>\s*genre\s*</i);
  });
});
