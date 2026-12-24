/**
 * Story 22-10 — Epic 22 smoke test (Foundation Rule #7): what the epic
 * changed, end to end, from a blank browser. If this test fails, epic 22 is
 * not done.
 *
 * Journey:
 *   blank context → loginAs(librarian) → a title of its own scanned on
 *   /catalog → on its page, part of a series name no series has is typed in
 *   the series field (22-6) → "Create series “…”" chosen with the keyboard,
 *   the series created in the "New series" modal (22-7) → the field holds
 *   the new series, the focus is on the position field → the title is
 *   assigned at position 1 → the series page lists the title → a cover
 *   uploaded by hand on the title page reads its `alt` in the user's
 *   language (22-8).
 *
 * The spec changes no instance-wide setting, so it runs in the default
 * `chromium` project, next to the other specs.
 *
 * Data: spec id "E1". The ISBN `specIsbn("E1", …)` is derived from the run
 * stamp and the attempt's slot, and the series name carries both, so a
 * re-run, a retry or `--repeat-each` on the same stack creates new rows; no
 * V-code is created. Assertions only on this spec's rows (Rule #23).
 */
import { test, expect } from "@playwright/test";
import { loginAs } from "../../helpers/auth";
import { specIsbn } from "../../helpers/isbn";
import { vcodeSlot } from "../../helpers/vcode";
import { scanTitleWithMetadata, uploadCoverByHand } from "../../helpers/catalog";
import { confirmModal, MODAL_DIALOG } from "../../helpers/modal";
import { expectHtmxProcessed } from "../../helpers/htmx";

const RUN = Math.floor(Date.now() / 1000) % 20000;

const CREATE_OPTION = /^(Create series|Créer la série) /;
const NO_MATCH = /No series matches|Aucune série ne correspond/;
/** `cover.alt_text` per page language (the librarian's is en or fr). */
const COVER_ALT: Record<string, RegExp> = { en: /^Cover of .+/, fr: /^Couverture de .+/ };
/** A name no earlier run on the same stack can have used. */
const STAMP = Date.now();

test.describe("Epic 22 smoke — a series created from the title page, the cover's alt text", () => {
  test("a scanned title gets a new series from its page, shows on the series page, and its cover has a localized alt", async ({
    page,
    context,
  }) => {
    // A scan, a metadata wait, a modal and an upload.
    test.setTimeout(120000);
    const slot = vcodeSlot();
    const isbn = specIsbn("E1", (RUN * 5 + slot) % 100000);
    const seriesName = `E1-${STAMP}-${slot} Série du parcours`;
    // What the librarian types: the start of the name only.
    const typed = seriesName.slice(0, -" du parcours".length);

    // A blank browser and a real login (Rule #7).
    await context.clearCookies();
    await loginAs(page, "librarian");

    // A title of this spec, scanned on /catalog; lands on its page.
    const titleId = await scanTitleWithMetadata(page, isbn);

    // 22-6 — the series field searches as one types; no series has the name.
    const field = page.locator("#assign-series");
    await field.click();
    await field.pressSequentially(typed);
    const create = page
      .locator("#assign-series-listbox")
      .getByRole("option", { name: CREATE_OPTION });
    await expect(create).toBeVisible({ timeout: 10000 });
    await expect(create).toContainText(typed);
    // No series has the name: the create option is the only one.
    await expect(page.locator("#assign-series-listbox").getByRole("option")).toHaveCount(1);
    await expect(page.locator("#assign-series-status")).toHaveText(NO_MATCH);

    // 22-7 — the create option, by keyboard, opens the "New series" modal
    // with the typed text; the name is completed there and the series
    // created.
    await field.press("ArrowDown");
    await expect(create).toHaveAttribute("aria-selected", "true");
    await field.press("Enter");

    const dialog = page.locator(MODAL_DIALOG);
    await expect(dialog).toBeVisible();
    const nameInput = dialog.locator("#series-name");
    await expect(nameInput).toHaveValue(typed);
    await expect(nameInput).toBeFocused();
    await expectHtmxProcessed(nameInput);
    await nameInput.fill(seriesName);
    await confirmModal(page);

    await expect(dialog).toHaveCount(0);
    await expect(field).toHaveValue(seriesName);
    await expect(page.locator("#assign-series-id")).not.toHaveValue("");
    await expect(page.locator("#assign-position")).toBeFocused();
    await expect(
      page.locator("#feedback-list .feedback-entry").filter({ hasText: seriesName }),
    ).toBeVisible();

    // The title assigned at position 1.
    await page.locator("#assign-position").fill("1");
    await page.locator("#assign-series-submit").click();
    const seriesLink = page.locator(`a[href^="/series/"]`, { hasText: seriesName });
    await expect(seriesLink).toBeVisible();
    await expect(page.locator("[data-series-position]")).toHaveText(/\b1\b/);

    // The series page lists the title.
    await seriesLink.click();
    await expect(page).toHaveURL(/\/series\/\d+$/);
    await expect(page.locator("h1")).toContainText(seriesName);
    await expect(page.locator(`a[href="/title/${titleId}"]`).first()).toBeVisible();

    // 22-8 — the title page's cover reads its alt in the user's language.
    await uploadCoverByHand(page, titleId);
    const cover = page.locator(`img[src*="/covers/${titleId}.jpg"]`).first();
    const lang = (await page.locator("html").getAttribute("lang")) ?? "";
    expect(Object.keys(COVER_ALT), "the librarian's page is in English or French").toContain(lang);
    await expect(cover).toHaveAttribute("alt", COVER_ALT[lang]!);
    await expect(page.locator(`a[href^="/series/"]`, { hasText: seriesName })).toBeVisible();
  });
});
