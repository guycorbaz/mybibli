/**
 * Story 22-2 (#788) — the default genre is found by its id.
 *
 * Renaming the default genre (into the library's language) no longer makes
 * the next scan create a new "Non classé"; "Make default" records another
 * genre; the default genre cannot be deleted.
 *
 * Instance-wide: it renames the genre every other worker's scans receive,
 * so it runs in its own Playwright project, chained after the others
 * (`instance-default-genre`), and puts the default back in `afterAll`.
 * Alone: `npx playwright test --no-deps specs/journeys/admin-default-genre.spec.ts`.
 *
 * Spec ID "DG".
 */
import { test, expect, Page } from "@playwright/test";
import { loginAs } from "../../helpers/auth";
import { csrfHeaders } from "../../helpers/csrf";
import { scanTitleWithMetadata } from "../../helpers/catalog";
import { specIsbn } from "../../helpers/isbn";
import { expectHtmxProcessed } from "../../helpers/htmx";

const PANEL = "/admin?tab=reference_data";

type Row = { id: string; name: string; version: string };

/** The genre row carrying the "Default" badge. */
async function defaultRow(page: Page): Promise<Row> {
  await page.goto(PANEL);
  const li = page.locator("#admin-ref-genres-list li", {
    has: page.locator("[data-default-genre-badge]"),
  });
  await expect(li).toHaveCount(1);
  const id = (await li.getAttribute("data-entry-id"))!;
  const name = (await li.locator("[data-action='inline-form-edit']").innerText()).trim();
  const version = (await li.locator("[data-action='inline-form-edit']").getAttribute("data-version"))!;
  return { id, name, version };
}

/** `settings.version` of the default-genre setting, as the page posts it. */
async function settingVersion(page: Page): Promise<string> {
  await page.goto(PANEL);
  const vals = await page
    .locator("[data-make-default-genre]")
    .first()
    .getAttribute("hx-vals");
  return JSON.parse(vals!).setting_version;
}

async function renameGenre(page: Page, id: string, version: string, name: string): Promise<void> {
  await page.goto(PANEL);
  const headers = await csrfHeaders(page);
  const res = await page.request.post(`/admin/reference-data/genres/${id}/rename`, {
    headers: { ...headers, "HX-Request": "true" },
    form: { name, version, _csrf_token: headers["X-CSRF-Token"] ?? "" },
  });
  expect(res.status(), await res.text()).toBe(200);
}

async function makeDefault(page: Page, id: string): Promise<void> {
  const setting_version = await settingVersion(page);
  const res = await page.request.post(`/admin/reference-data/genres/${id}/make-default`, {
    headers: { ...(await csrfHeaders(page)), "HX-Request": "true" },
    form: { setting_version },
  });
  expect(res.status(), await res.text()).toBe(200);
}

/** Delete a genre the spec created (never the default: refused). */
async function deleteGenre(page: Page, name: string): Promise<void> {
  await page.goto(PANEL);
  const li = page.locator("#admin-ref-genres-list li", { hasText: name });
  if ((await li.count()) !== 1) return;
  const id = (await li.getAttribute("data-entry-id"))!;
  const version = (await li.locator("[data-action='inline-form-edit']").getAttribute("data-version"))!;
  const headers = await csrfHeaders(page);
  const res = await page.request.post(`/admin/reference-data/genres/${id}/delete`, {
    headers: { ...headers, "HX-Request": "true" },
    form: { version, _csrf_token: headers["X-CSRF-Token"] ?? "" },
  });
  expect(res.status(), await res.text()).toBe(200);
}

test.describe("Story 22-2 — the default genre is found by its id", () => {
  let original: Row | null = null;
  const other = `DG-Other-${crypto.randomUUID().slice(0, 8)}`;

  test.afterAll(async ({ browser }) => {
    if (!original) return;
    const page = await browser.newPage();
    await loginAs(page, "admin");
    const current = await defaultRow(page);
    if (current.id !== original.id) {
      await makeDefault(page, original.id);
    }
    const back = await defaultRow(page);
    if (back.name !== original.name) {
      await renameGenre(page, back.id, back.version, original.name);
    }
    await deleteGenre(page, other);
    await page.close();
  });

  test("a renamed default receives scans, Make default moves it, and it cannot be deleted", async ({
    page,
  }) => {
    await loginAs(page, "admin");
    original = await defaultRow(page);
    const renamed = `DG-Default-${crypto.randomUUID().slice(0, 8)}`;
    await renameGenre(page, original.id, original.version, renamed);

    // A new scan files the title under the renamed default — no new
    // "Non classé" appears.
    const titleId = await scanTitleWithMetadata(page, specIsbn("DG", 1));
    await page.goto(`/title/${titleId}`);
    await expect(page.locator("#title-metadata")).toContainText(renamed);
    await page.goto(PANEL);
    await expect(
      page.locator("#admin-ref-genres-list").getByText("Non classé", { exact: true }),
    ).toHaveCount(0);

    // Make default on a genre the spec creates: the badge moves.
    await page.getByRole("button", { name: /Add genre|Ajouter un genre/i }).click();
    const addSlot = page.locator("#admin-ref-genres-add");
    await addSlot.locator('input[name="name"]').fill(other);
    await addSlot.getByRole("button", { name: /Save|Enregistrer/i }).click();
    const otherRow = page.locator("#admin-ref-genres-list li", { hasText: other });
    await expect(otherRow).toHaveCount(1, { timeout: 10000 });
    const makeDefault = otherRow.getByRole("button", {
      name: new RegExp(`^(Make default|Définir par défaut)\\b.*${other}`),
    });
    // The row was just swapped in: wait for htmx to wire its button, or an
    // Enter in the settle window does nothing.
    await expectHtmxProcessed(makeDefault);
    await makeDefault.focus();
    await makeDefault.press("Enter");
    const badge = otherRow.locator("[data-default-genre-badge]");
    await expect(badge).toBeVisible({ timeout: 10000 });
    // Rule #21 — focus stays on the row's control (the badge that replaced
    // the button), not on the page body.
    await expect(badge).toBeFocused();
    await expect(page.locator("#feedback-list")).toContainText(
      /is now the default genre|est maintenant le genre par défaut/,
    );

    // The default genre cannot be deleted, even unused: the refusal shows.
    await otherRow.getByRole("button", { name: /Delete|Supprimer/i }).click();
    await expect(page.locator("#feedback-list")).toContainText(
      /cannot be deleted: it is the default genre|ne peut pas être supprimé : c’est le genre par défaut/,
      { timeout: 10000 },
    );
    await expect(page.locator("#admin-modal-slot dialog")).toHaveCount(0);
    await expect(otherRow).toHaveCount(1);
  });
});
