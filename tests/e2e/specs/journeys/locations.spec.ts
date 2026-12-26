import { test, expect, type Page, type Route } from "@playwright/test";
import { confirmModal } from "../../helpers/modal";
import AxeBuilder from "@axe-core/playwright";
import { loginAs } from "../../helpers/auth";
import { createChildLocation, createLocation } from "../../helpers/locations";
import { simulateScan } from "../../helpers/scanner";
import { effectiveOpacity, expectReallySeen } from "../../helpers/visibility";

// Story 20-5 (#700) — the tree is a nested list: each location an
// `li[data-tree-node-id]` whose first child is the row `div` (toggle, link,
// controls). Filter the row `div`, never the `li`: an `li` filtered by text
// also matches every ancestor `li` (it contains the child's text).
const ROW = "li[data-tree-node-id] > div";

/** The row of the first location whose row text contains `name`. */
function rowOf(page: Page, name: string) {
  return page.locator(ROW).filter({ hasText: name }).first();
}

/** The id of a location, read from its row's edit link. */
async function idOf(page: Page, name: string): Promise<string> {
  const edit = page.getByRole("link", {
    name: new RegExp(`^(Edit|Modifier) ${name}$`),
  });
  await expect(edit).toHaveCount(1, { timeout: 5000 });
  const id = (await edit.getAttribute("href"))?.match(/\/locations\/(\d+)/)?.[1];
  expect(id, `edit link of ${name} carries its id`).toBeTruthy();
  return id!;
}

const WCAG_TAGS = ["wcag2a", "wcag2aa", "wcag22aa"];

test.describe("Location Hierarchy CRUD (Story 2-1)", () => {
  test.beforeEach(async ({ page }) => {
    await loginAs(page);
  });

  // AC6: Tree display + empty state
  test("locations page loads with title", async ({ page }) => {
    await page.goto("/locations");
    await expect(page.locator("h1")).toBeVisible();
  });

  // AC8: L-code auto-proposed
  test("L-code is auto-proposed in create form", async ({ page }) => {
    await page.goto("/locations");

    await page.locator("summary").filter({ hasText: /add root/i }).click();

    const lcodeInput = page.locator("#new-lcode");
    const value = await lcodeInput.inputValue();
    expect(value).toMatch(/^L\d{4}$/);
  });

  // AC1: Create root location
  test("create root location → appears in tree", async ({ page }) => {
    await page.goto("/locations");

    await page.locator("summary").filter({ hasText: /add root/i }).click();
    await page.locator("#new-name").fill("LO-TestMaison");
    await page.locator("#new-lcode").fill("L5001");
    await page.locator("#add-root-submit").click();

    await expect(page).toHaveURL(/\/locations/, { timeout: 5000 });
    await expect(page.locator("text=LO-TestMaison")).toBeVisible();
  });

  // AC1: Create child location (nested under parent)
  test("create child location → appears nested", async ({ page }) => {
    await page.goto("/locations");

    // Create parent first
    await page.locator("summary").filter({ hasText: /add root/i }).click();
    await page.locator("#new-name").fill("LO-ParentLoc");
    await page.locator("#new-lcode").fill("L5002");
    await page.locator("#add-root-submit").click();
    await expect(page).toHaveURL(/\/locations/, { timeout: 5000 });
    await expect(page.locator("text=LO-ParentLoc")).toBeVisible();

    // Get parent's ID from its edit link
    const editLink = page.locator('a[aria-label*="LO-ParentLoc"][href*="/edit"]').first();
    await expect(editLink).toBeVisible({ timeout: 3000 });
    const href = await editLink.getAttribute("href");
    const parentId = href?.match(/\/locations\/(\d+)/)?.[1];
    expect(parentId).toBeTruthy();

    // Create child as root first
    await page.locator("summary").filter({ hasText: /add root/i }).click();
    await page.locator("#new-name").fill("LO-ChildLoc");
    await page.locator("#new-lcode").fill("L5003");
    await page.locator("#add-root-submit").click();
    await expect(page).toHaveURL(/\/locations/, { timeout: 5000 });
    await expect(page.locator("text=LO-ChildLoc")).toBeVisible();

    // Edit child to set parent
    const childEditLink = page.locator('a[aria-label*="LO-ChildLoc"][href*="/edit"]').first();
    await expect(childEditLink).toBeVisible({ timeout: 3000 });
    await childEditLink.click();
    await expect(page).toHaveURL(/\/locations\/\d+\/edit/);

    const parentSelect = page.locator("#edit-parent");
    await parentSelect.selectOption(parentId!);
    await page.locator("#edit-location-submit").click();
    await expect(page).toHaveURL(/\/locations/, { timeout: 5000 });

    // Both parent and child should be visible in the tree
    await expect(page.locator("text=LO-ParentLoc")).toBeVisible();
    await expect(page.locator("text=LO-ChildLoc")).toBeVisible();
  });

  // AC2: Edit location name
  test("edit location name → redirects back to tree", async ({ page }) => {
    await page.goto("/locations");

    // Create a location first
    await page.locator("summary").filter({ hasText: /add root/i }).click();
    await page.locator("#new-name").fill("LO-EditTest");
    await page.locator("#new-lcode").fill("L5004");
    await page.locator("#add-root-submit").click();
    await expect(page).toHaveURL(/\/locations/, { timeout: 5000 });

    // Click edit on the specific location
    const editLink = page.locator('a[aria-label*="LO-EditTest"][href*="/edit"]').first();
    await expect(editLink).toBeVisible({ timeout: 5000 });
    await editLink.click();
    await expect(page).toHaveURL(/\/locations\/\d+\/edit/);

    // Change name and submit. Fix #296 — the empty-`parent_id=` form
    // body now deserializes cleanly to `None`, so the previous
    // workaround that stripped the `name="parent_id"` attribute
    // client-side is gone. If this test starts 422-ing again, the
    // `deserialize_optional_u64` wiring on `UpdateLocationForm` got
    // dropped.
    const nameInput = page.locator("#edit-name");
    await nameInput.clear();
    await nameInput.fill("LO-EditedName");

    await page.locator("#edit-location-submit").click();

    // Should redirect back to locations
    await expect(page).toHaveURL(/\/locations/, { timeout: 5000 });
    await expect(page.locator("text=LO-EditedName")).toBeVisible();
  });

  // Fix #296 — production-reproducer. Ticking "Emplacement
  // organisationnel" (CR #280) on a ROOT location used to fail with
  // `Failed to deserialize form body: parent_id: cannot parse
  // integer from empty string` because the `<select name="parent_id">
  // <option value="">None</option></select>` submits an empty string
  // for root locations. The form struct now uses
  // `deserialize_optional_u64`, so this round-trips cleanly.
  test("Fix #296 — toggle organisationnel on a root location", async ({
    page,
  }) => {
    await page.goto("/locations");

    // Create a root location.
    await page.locator("summary").filter({ hasText: /add root/i }).click();
    await page.locator("#new-name").fill("LO-OrgRoot");
    await page.locator("#new-lcode").fill("L5099");
    await page.locator("#add-root-submit").click();
    await expect(page).toHaveURL(/\/locations/, { timeout: 5000 });

    // Open its edit form.
    const editLink = page
      .locator('a[aria-label*="LO-OrgRoot"][href*="/edit"]')
      .first();
    await expect(editLink).toBeVisible({ timeout: 5000 });
    await editLink.click();
    await expect(page).toHaveURL(/\/locations\/\d+\/edit/);

    // Sanity: parent is None — this is the empty-string-on-submit path.
    const parentSelect = page.locator("#edit-parent");
    await expect(parentSelect).toBeVisible();
    expect(await parentSelect.inputValue()).toBe("");

    // Tick the organisationnel checkbox + submit.
    await page.locator("#edit-organizational").check();
    await page.locator("#edit-location-submit").click();

    // Must redirect to /locations (NOT 400 the deserialize error
    // body). Pre-fix this was 400 with the bare error string.
    await expect(page).toHaveURL(/\/locations/, { timeout: 5000 });
    await expect(page.locator("text=LO-OrgRoot")).toBeVisible();
  });

  // AC3: Delete empty location — #698: through the UX-DR8 modal (the native
  // `hx-confirm` was English and not watched by scanner-guard).
  test("delete empty location through the modal → removed from tree", async ({ page }) => {
    await page.goto("/locations");

    await page.locator("summary").filter({ hasText: /add root|ajouter/i }).click();
    await page.locator("#new-name").fill("LO-ToDelete");
    await page.locator("#new-lcode").fill("L5005");
    await page.locator("#add-root-submit").click();
    const row = rowOf(page, "LO-ToDelete");
    await expect(row).toBeVisible({ timeout: 5000 });

    const deleteBtn = row.locator("button[data-modal-trigger]");
    await expect(deleteBtn).toHaveAttribute("aria-label", /Delete LO-ToDelete|Supprimer LO-ToDelete/);
    await deleteBtn.click();

    const dialog = page.locator("#modal-slot dialog[open]");
    await expect(dialog).toBeVisible({ timeout: 5000 });
    await expect(dialog).toContainText(/LO-ToDelete \(L5005\)/);
    await expect(page.locator("[data-modal-default-focus]")).toBeFocused({ timeout: 2000 });

    // #698 — a scanner burst ending in Enter while Confirm holds focus must
    // not confirm the deletion (scanner-guard watches the modal).
    await page.keyboard.press("Tab");
    const confirmBtn = page.locator("[data-modal-confirm]");
    await expect(confirmBtn).toBeFocused({ timeout: 2000 });
    const deletes: string[] = [];
    page.on("request", (r) => {
      if (r.method() === "DELETE" && r.url().includes("/locations/")) deletes.push(r.url());
    });
    await simulateScan(page, "body", "9782070360246");
    await expect(dialog).toBeVisible({ timeout: 1000 });
    await expect(confirmBtn).toBeFocused();
    expect(deletes, "the scanner's Enter must not send the delete").toHaveLength(0);

    await confirmModal(page, dialog);
    await expect(dialog).toHaveCount(0, { timeout: 5000 });
    expect(deletes).toHaveLength(1);
    await expect(page.locator(ROW).filter({ hasText: "LO-ToDelete" })).toHaveCount(0, {
      timeout: 5000,
    });
    await expect(page.locator("#feedback-list .feedback-entry").first()).toContainText(
      /Location deleted|Emplacement supprimé/,
    );
    // Rule #21 — the trigger left with the row: focus goes to the
    // "add root location" summary (a root row's fallback), not <body>.
    await expect(page.locator("#add-root-summary")).toBeFocused();
  });

  // #698 — a refusal (child locations) shows inside the open modal, in the
  // request language, and nothing is deleted.
  test("deleting a location with children is refused inside the modal", async ({ page }) => {
    await page.goto("/locations");
    await page.locator("summary").filter({ hasText: /add root|ajouter/i }).click();
    await page.locator("#new-name").fill("LO-698-Parent");
    await page.locator("#new-lcode").fill("L5698");
    await page.locator("#add-root-submit").click();
    // The parent's `li` (its inline form sits outside the row `div`), reached
    // through its own row so no ancestor `li` can match.
    const parent = rowOf(page, "LO-698-Parent").locator("xpath=..");
    await expect(parent).toBeVisible({ timeout: 5000 });

    await parent.locator("[data-locations-toggle]").first().click();
    const childForm = parent.locator('form[id^="add-child-"]').first();
    await childForm.locator('input[name="name"]').fill("LO-698-Child");
    await childForm.locator('input[name="label"]').fill("L5699");
    await childForm.locator('button[type="submit"]').click();
    await expect(rowOf(page, "LO-698-Child")).toBeVisible({
      timeout: 5000,
    });

    const parentRow = page.locator(ROW).filter({ hasText: "LO-698-Parent" }).first();
    await parentRow.locator("button[data-modal-trigger]").click();
    const dialog = page.locator("#modal-slot dialog[open]");
    await expect(dialog).toBeVisible({ timeout: 5000 });
    await confirmModal(page);

    await expect(dialog.locator("[data-modal-error]")).toContainText(
      /has child locations|contient des emplacements enfants/,
      { timeout: 5000 },
    );
    await expect(dialog).toBeVisible();
    // Shown once, in the modal — no generic "Server error" line behind it.
    await expect(page.locator("#feedback-list")).not.toContainText(/Server error|Erreur serveur/i);
    await page.keyboard.press("Escape");
    await expect(parent).toBeVisible();

    // Deleting the child: focus falls back to the parent row's link (Rule #21).
    const childRow = page.locator(ROW).filter({ hasText: "LO-698-Child" }).first();
    await childRow.locator("button[data-modal-trigger]").click();
    await expect(dialog).toBeVisible({ timeout: 5000 });
    await confirmModal(page);
    await expect(dialog).toHaveCount(0, { timeout: 5000 });
    await expect(page.locator(ROW).filter({ hasText: "LO-698-Child" })).toHaveCount(0);
    await expect(parentRow.locator('a[href^="/location/"]')).toBeFocused();
  });

  // #698 — a Librarian adds and edits, but only an Admin may delete: no dead
  // delete control for a Librarian.
  test("a librarian sees add and edit controls but no delete", async ({ page, context }) => {
    await page.goto("/locations");
    await page.locator("summary").filter({ hasText: /add root|ajouter/i }).click();
    await page.locator("#new-name").fill("LO-698-Librarian");
    await page.locator("#new-lcode").fill("L5700");
    await page.locator("#add-root-submit").click();
    await expect(page.locator("text=LO-698-Librarian")).toBeVisible({ timeout: 5000 });

    await context.clearCookies();
    await loginAs(page, "librarian");
    await page.goto("/locations");
    const row = page.locator(ROW).filter({ hasText: "LO-698-Librarian" }).first();
    await expect(row.locator('a[href$="/edit"]')).toHaveCount(1);
    await expect(row.locator("[data-locations-toggle]")).toHaveCount(1);
    await expect(row.locator("button[data-modal-trigger]")).toHaveCount(0);
  });

  // #698 — in French: the control labels, the modal and the refusal copy.
  test("in French, the tree controls and the delete modal speak French", async ({ page, context }) => {
    await context.addCookies([{ name: "lang", value: "fr", domain: "localhost", path: "/" }]);
    await page.goto("/locations");
    await page.locator("#add-root-summary").click();
    await page.locator("#new-name").fill("LO-698-FR");
    await page.locator("#new-lcode").fill("L5701");
    await page.locator("#add-root-submit").click();
    const row = page.locator(ROW).filter({ hasText: "LO-698-FR" }).first();
    await expect(row.locator('a[aria-label="Modifier LO-698-FR"]')).toHaveCount(1, { timeout: 5000 });
    await expect(row.locator('button[aria-label="Ajouter un emplacement dans LO-698-FR"]')).toHaveCount(1);
    const trigger = row.locator('button[aria-label="Supprimer LO-698-FR"]');
    await trigger.click();
    const dialog = page.locator("#modal-slot dialog[open]");
    await expect(dialog).toContainText("Supprimer LO-698-FR (L5701) ?", { timeout: 5000 });
    await expect(dialog).toContainText("Corbeille");
    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);

    // The refusal, in French: give the row a child, then try to delete it.
    await row.locator("[data-locations-toggle]").click();
    const childForm = page.locator('form[id^="add-child-"]:visible').first();
    await childForm.locator('input[name="name"]').fill("LO-698-FR-Child");
    await childForm.locator('input[name="label"]').fill("L5704");
    await childForm.locator('button[type="submit"]').click();
    await expect(page.locator("text=LO-698-FR-Child")).toBeVisible({ timeout: 5000 });
    await page
      .locator(ROW)
      .filter({ hasText: "LO-698-FR" })
      .first()
      .locator('button[aria-label="Supprimer LO-698-FR"]')
      .click();
    await expect(dialog).toBeVisible({ timeout: 5000 });
    await confirmModal(page);
    await expect(dialog.locator("[data-modal-error]")).toContainText("Suppression impossible", {
      timeout: 5000,
    });
  });

  // #698 — the location was deleted in another tab: opening the modal says
  // so, removes the stale row, keeps focus on the page (Rule #21).
  test("a location deleted in another tab: the stale row goes, focus stays on the page", async ({ page }) => {
    await page.goto("/locations");
    await page.locator("#add-root-summary").click();
    await page.locator("#new-name").fill("LO-698-Gone");
    await page.locator("#new-lcode").fill("L5702");
    await page.locator("#add-root-submit").click();
    const row = rowOf(page, "LO-698-Gone");
    await expect(row).toBeVisible({ timeout: 5000 });
    const href = await row.locator('a[href$="/edit"]').getAttribute("href");
    const id = href?.match(/\/locations\/(\d+)/)?.[1];
    expect(id).toBeTruthy();

    // "Another tab": the same session deletes it through the route.
    const csrf = await page.locator('meta[name="csrf-token"]').getAttribute("content");
    const res = await page.request.delete(`/locations/${id}`, {
      headers: { "X-CSRF-Token": csrf ?? "", "HX-Request": "true" },
    });
    expect(res.status()).toBe(200);

    await row.locator("button[data-modal-trigger]").click();
    await expect(page.locator("#feedback-list .feedback-entry").first()).toContainText(
      /already deleted by another session|déjà été supprimé par une autre session/,
      { timeout: 5000 },
    );
    await expect(page.locator("#modal-slot dialog[open]")).toHaveCount(0);
    await expect(page.locator(ROW).filter({ hasText: "LO-698-Gone" })).toHaveCount(0);
    await expect(page.locator("#add-root-summary")).toBeFocused();
  });

  // Review 19-1 — a Confirm answered with an empty error body (a proxy's
  // 502) is not lost: the generic line still appears.
  test("an empty error answer to the modal's Confirm still shows a message", async ({ page }) => {
    await page.goto("/locations");
    await page.locator("#add-root-summary").click();
    await page.locator("#new-name").fill("LO-698-502");
    await page.locator("#new-lcode").fill("L5703");
    await page.locator("#add-root-submit").click();
    const row = page.locator(ROW).filter({ hasText: "LO-698-502" }).first();
    await expect(row).toBeVisible({ timeout: 5000 });

    await page.route("**/locations/*", (route) =>
      route.request().method() === "DELETE"
        ? route.fulfill({ status: 502, body: "" })
        : route.continue(),
    );
    await row.locator("button[data-modal-trigger]").click();
    await expect(page.locator("#modal-slot dialog[open]")).toBeVisible({ timeout: 5000 });
    await confirmModal(page);
    // Shown inside the modal, where the user is looking — not behind it.
    const region = page.locator("#modal-slot dialog[open] [data-modal-error]");
    await expect(region).toBeVisible({ timeout: 5000 });
    await expect(region).toContainText(/Server error|Erreur serveur/i);
    await expect(page.locator("#feedback-list")).not.toContainText(/Server error|Erreur serveur/i);
  });

  // Story 22-9 (#710 item 1) — a failed answer that is not one feedback
  // entry (a reverse proxy's HTML 502 page during a redeploy) is never
  // shown raw: the modal reads the localized generic line instead.
  test("a foreign error page answering the modal's Confirm reads the generic line", async ({ page }) => {
    await page.goto("/locations");
    await page.locator("#add-root-summary").click();
    await page.locator("#new-name").fill("LO-710-Proxy");
    await page.locator("#new-lcode").fill("L5717");
    await page.locator("#add-root-submit").click();
    const row = page.locator(ROW).filter({ hasText: "LO-710-Proxy" }).first();
    await expect(row).toBeVisible({ timeout: 5000 });

    await page.route("**/locations/*", (route) =>
      route.request().method() === "DELETE"
        ? route.fulfill({
            status: 502,
            contentType: "text/html",
            body: "<html><head><title>502 Bad Gateway</title></head><body><center><h1>502 Bad Gateway</h1></center><hr><center>nginx</center></body></html>",
          })
        : route.continue(),
    );
    await row.locator("button[data-modal-trigger]").click();
    const dialog = page.locator("#modal-slot dialog[open]");
    await expect(dialog).toBeVisible({ timeout: 5000 });
    await confirmModal(page);

    const region = dialog.locator("[data-modal-error]");
    await expect(region).toBeVisible({ timeout: 5000 });
    await expect(region).toHaveText(
      /^(Server error \(502\) — please try again\.|Erreur serveur \(502\) — veuillez réessayer\.)$/,
    );
    await expect(region).not.toContainText(/Bad Gateway|nginx/);
    await expect(region.locator("h1, hr, center")).toHaveCount(0);
    // The modal stays open; nothing behind it; the row is still there.
    await expect(dialog).toBeVisible();
    await expect(page.locator("#feedback-list")).not.toContainText(/Server error|Erreur serveur|Bad Gateway/i);
    await page.unroute("**/locations/*");

    // Review pass 1 (defensive): an error entry that kept its `HX-Retarget`
    // (what a layer outside the retarget guard could answer) is read in the
    // modal too — it used to leave the modal open with no message.
    await page.route("**/locations/*", (route) =>
      route.request().method() === "DELETE"
        ? route.fulfill({
            status: 503,
            contentType: "text/html",
            headers: { "HX-Retarget": "#feedback-list", "HX-Reswap": "beforeend" },
            body: '<div class="feedback-entry" role="status">LO-710 maintenance entry</div>',
          })
        : route.continue(),
    );
    await confirmModal(page);
    await expect(region.locator(".feedback-entry")).toHaveText("LO-710 maintenance entry", { timeout: 5000 });
    await expect(dialog).toBeVisible();
    await expect(page.locator("#feedback-list")).not.toContainText("LO-710 maintenance entry");
    await page.unroute("**/locations/*");
    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);
    await expect(row).toBeVisible();
  });

  // Story 22-9 (#710 item 2) — a network error on the Confirm used to
  // close the modal as if the delete had succeeded.
  test("a network error on the modal's Confirm keeps the modal open with a message", async ({ page }) => {
    await page.goto("/locations");
    await page.locator("#add-root-summary").click();
    await page.locator("#new-name").fill("LO-710-Network");
    await page.locator("#new-lcode").fill("L5718");
    await page.locator("#add-root-submit").click();
    const row = page.locator(ROW).filter({ hasText: "LO-710-Network" }).first();
    await expect(row).toBeVisible({ timeout: 5000 });

    await page.route("**/locations/*", (route) =>
      route.request().method() === "DELETE" ? route.abort("connectionreset") : route.continue(),
    );
    await row.locator("button[data-modal-trigger]").click();
    const dialog = page.locator("#modal-slot dialog[open]");
    await expect(dialog).toBeVisible({ timeout: 5000 });
    await confirmModal(page);

    const region = dialog.locator("[data-modal-error]");
    await expect(region).toHaveText(
      // Story 23-10 (#805): no answer has its own text, never "(0)".
      /^(mybibli did not answer\.|mybibli n’a pas répondu\.) [^()]+$/,
      { timeout: 5000 },
    );
    await expect(dialog).toHaveCount(1);
    await expect(row).toHaveCount(1);
  });

  // Story 23-10 (#802) — an error answering a Confirm whose modal was closed
  // before the answer used to be shown nowhere.
  test("an error answering after the modal was closed shows once in the page's list", async ({ page }) => {
    await page.goto("/locations");
    await page.locator("#add-root-summary").click();
    await page.locator("#new-name").fill("LO-802-Closed");
    await page.locator("#new-lcode").fill("L5719");
    await page.locator("#add-root-submit").click();
    const row = page.locator(ROW).filter({ hasText: "LO-802-Closed" }).first();
    await expect(row).toBeVisible({ timeout: 5000 });
    const dialog = page.locator("#modal-slot dialog[open]");
    const list = page.locator("#feedback-list");

    // Confirm, close the modal while the answer is on its way, then answer.
    async function closeThenAnswer(answer: (route: Route) => Promise<void>): Promise<void> {
      let received!: () => void;
      let release!: () => void;
      const asked = new Promise<void>((r) => (received = r));
      const closed = new Promise<void>((r) => (release = r));
      await page.route("**/locations/*", async (route) => {
        if (route.request().method() !== "DELETE") return route.continue();
        received();
        await closed;
        await answer(route);
      });
      await row.locator("button[data-modal-trigger]").click();
      await expect(dialog).toBeVisible({ timeout: 5000 });
      await confirmModal(page);
      await asked;
      await page.keyboard.press("Escape");
      await expect(dialog).toHaveCount(0);
      release();
    }

    await closeThenAnswer((route) =>
      route.fulfill({
        status: 409,
        contentType: "text/html",
        body: '<div class="feedback-entry" role="alert">LO-802 refused</div>',
      }),
    );
    await expect(list.locator(".feedback-entry")).toHaveText(["LO-802 refused"], { timeout: 5000 });
    await page.unroute("**/locations/*");

    // A foreign page is never shown raw; no answer at all has its own text.
    await closeThenAnswer((route) =>
      route.fulfill({ status: 502, contentType: "text/html", body: "<h1>Bad Gateway</h1>" }),
    );
    await expect(list.locator(".feedback-entry").first()).toContainText(/(Server error|Erreur serveur) \(502\)/);
    await page.unroute("**/locations/*");
    await closeThenAnswer((route) => route.abort("connectionreset"));
    await expect(list.locator(".feedback-entry").first()).toContainText(/did not answer|n’a pas répondu/);
    await page.unroute("**/locations/*");
    await expect(list.locator(".feedback-entry")).toHaveCount(3);
    await expect(list).not.toContainText("Bad Gateway");

    // The modal works again: the real refusal-free delete goes through.
    await row.locator("button[data-modal-trigger]").click();
    await expect(dialog).toBeVisible({ timeout: 5000 });
    await confirmModal(page);
    await expect(row).toHaveCount(0, { timeout: 5000 });
    await expect(dialog).toHaveCount(0);
  });

  // Story 23-10 (#802) — the late success of a closed modal used to close
  // the next one, with what was typed in it.
  test("a late success never closes the modal opened meanwhile", async ({ page }) => {
    await page.goto("/locations");
    for (const [name, code] of [["LO-802-First", "L5720"], ["LO-802-Second", "L5721"]]) {
      await page.goto("/locations");
      await page.locator("#add-root-summary").click();
      await page.locator("#new-name").fill(name!);
      await page.locator("#new-lcode").fill(code!);
      await page.locator("#add-root-submit").click();
      await expect(rowOf(page, name!)).toBeVisible({ timeout: 5000 });
    }
    let received!: () => void;
    let release!: () => void;
    const asked = new Promise<void>((r) => (received = r));
    const opened = new Promise<void>((r) => (release = r));
    await page.route("**/locations/*", async (route) => {
      if (route.request().method() !== "DELETE") return route.continue();
      received();
      await opened;
      await route.fulfill({
        status: 200,
        contentType: "text/html",
        headers: { "HX-Trigger-After-Swap": "modal-close", "HX-Reswap": "none" },
        body: "",
      });
    });
    const dialog = page.locator("#modal-slot dialog[open]");
    await rowOf(page, "LO-802-First").locator("button[data-modal-trigger]").click();
    await expect(dialog).toContainText("LO-802-First", { timeout: 5000 });
    await confirmModal(page);
    await asked;
    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);
    await rowOf(page, "LO-802-Second").locator("button[data-modal-trigger]").click();
    await expect(dialog).toContainText("LO-802-Second", { timeout: 5000 });

    // The event reached the page, and the second modal is still there.
    const closeEvent = page.evaluate(
      () => new Promise<void>((r) => document.body.addEventListener("modal-close", () => r(), { once: true })),
    );
    release();
    await closeEvent;
    await expect(dialog).toContainText("LO-802-Second");
  });

  // Story 23-10 (#802) — the real CSRF refusal of an expired session.
  for (const closing of [true, false]) test(`a session expired at the Confirm is said (modal ${closing ? "closed meanwhile" : "left open"})`, async ({ page }) => {
    const name = closing ? "LO-802-Session" : "LO-802-Waiting";
    await page.goto("/locations");
    await page.locator("#add-root-summary").click();
    await page.locator("#new-name").fill(name);
    await page.locator("#new-lcode").fill(closing ? "L5722" : "L5723");
    await page.locator("#add-root-submit").click();
    const row = rowOf(page, name);
    await expect(row).toBeVisible({ timeout: 5000 });
    let received!: () => void;
    let release!: () => void;
    const asked = new Promise<void>((r) => (received = r));
    const closed = new Promise<void>((r) => (release = r));
    await page.route("**/locations/*", async (route) => {
      if (route.request().method() !== "DELETE") return route.continue();
      received();
      await closed;
      await route.continue();
    });
    await row.locator("button[data-modal-trigger]").click();
    const dialog = page.locator("#modal-slot dialog[open]");
    await expect(dialog).toBeVisible({ timeout: 5000 });
    await page.context().clearCookies();
    await confirmModal(page);
    await asked;
    if (closing) {
      await page.keyboard.press("Escape");
      await expect(dialog).toHaveCount(0);
    }
    release();
    const entries = page.locator("#feedback-list .feedback-entry");
    await expect(entries).toContainText([/Session expired|Session expirée/], { timeout: 5000 });
    await expect(entries).toHaveCount(1);
    await expect(dialog).toHaveCount(0);
  });

  // AC9: Node type dropdown has options
  test("node type dropdown shows configured types", async ({ page }) => {
    await page.goto("/locations");

    await page.locator("summary").filter({ hasText: /add root/i }).click();

    const typeSelect = page.locator("#new-type");
    const options = await typeSelect.locator("option").allTextContents();

    // Should have at least the 4 seeded types
    expect(options.length).toBeGreaterThanOrEqual(4);
    expect(options).toContain("Room");
    expect(options).toContain("Furniture");
    expect(options).toContain("Shelf");
    expect(options).toContain("Box");
  });

  // #695 regression — the row's add / edit / delete controls are visible at
  // rest (dimmed), at full opacity on hover and on keyboard focus. Effective
  // opacity (helpers/visibility.ts), because Playwright's toBeVisible()
  // treats opacity 0 as visible — and the E2E stack is the Docker image,
  // where the bug lived.
  test("tree row controls are visible at rest, full on hover and focus", async ({ page }) => {
    await page.goto("/locations");
    await page.locator("summary").filter({ hasText: /add root|ajouter/i }).click();
    await page.locator("#new-name").fill("LO-Controls695");
    await page.locator("#new-lcode").fill("L5695");
    await page.locator("#add-root-submit").click();

    const row = page
      .locator(ROW)
      .filter({ hasText: "LO-Controls695" })
      .first();
    const editLink = row.locator('a[aria-label="Edit LO-Controls695"]');
    // Wait for the created row (the URL is /locations before and after).
    await expect(editLink).toHaveCount(1, { timeout: 5000 });
    const controls = editLink.locator("xpath=..");
    const opacity = () => effectiveOpacity(controls);

    await page.mouse.move(0, 0);
    await expectReallySeen(controls);
    await expect.poll(opacity).toBeLessThan(1);

    await row.hover();
    await expect.poll(opacity).toBe(1);

    // A real keyboard journey: Tab from the row's name link onto its controls.
    await page.mouse.move(0, 0);
    await row.locator('a[href^="/location/"]').focus();
    await page.keyboard.press("Tab");
    await expect(row.locator('button[aria-label^="Add a location under LO-Controls695"]')).toBeFocused();
    await expect.poll(opacity).toBe(1);
  });

  // AC4/AC5: Delete guards tested via API (HTMX delete returns error HTML)
  // These are harder to test in E2E without seeded data with volumes/children,
  // but the unit tests cover the service logic. The E2E verifies the UI flow.

  // Issue #185 regression — inline "add child" form must carry the CSRF token
  // and create the sub-location in-place (not silently redirect to /).
  test("inline add-child form creates the sub-location and stays on /locations", async ({
    page,
  }) => {
    await page.goto("/locations");

    // Create the parent.
    await page.locator("summary").filter({ hasText: /add root/i }).click();
    await page.locator("#new-name").fill("LO-IssueOneEightFive-Parent");
    await page.locator("#new-lcode").fill("L5185");
    await page.locator("#add-root-submit").click();
    await expect(page).toHaveURL(/\/locations\/?$/, { timeout: 5000 });
    await expect(
      page.locator("text=LO-IssueOneEightFive-Parent"),
    ).toBeVisible();

    // Extract the parent's id from its edit link so we can target its own
    // inline "add child" toggle button (`data-locations-toggle="add-child-{id}"`).
    const parentEditLink = page
      .locator('a[aria-label*="LO-IssueOneEightFive-Parent"][href*="/edit"]')
      .first();
    await expect(parentEditLink).toBeVisible({ timeout: 3000 });
    const parentHref = await parentEditLink.getAttribute("href");
    const parentId = parentHref?.match(/\/locations\/(\d+)/)?.[1];
    expect(parentId).toBeTruthy();

    // Expand the inline child form (issue #185: this form is rendered by Rust
    // HTML literal, not via Askama template — it bypassed the CSRF audit).
    await page
      .locator(`[data-locations-toggle="add-child-${parentId}"]`)
      .click();

    const childForm = page.locator(`#add-child-${parentId}`);
    await expect(childForm).toBeVisible();

    // The CSRF synchronizer token MUST be present as a hidden input — this is
    // exactly what was missing in 1.1.0 and what caused the silent redirect.
    await expect(
      childForm.locator('input[name="_csrf_token"]'),
    ).toHaveCount(1);

    // Fill the form and submit.
    await childForm.locator('input[name="name"]').fill(
      "LO-IssueOneEightFive-Child",
    );
    await childForm.locator('input[name="label"]').fill("L5186");
    await childForm.locator('button[type="submit"]').click();

    // Before the fix: the POST was rejected, the user landed on /. After the
    // fix: the POST succeeds and we redirect back to /locations.
    await expect(page).toHaveURL(/\/locations\/?$/, { timeout: 5000 });
    await expect(page).not.toHaveURL(/^\/(\?|$)/);
    await expect(
      page.locator("text=LO-IssueOneEightFive-Child"),
    ).toBeVisible();
  });

  // ─── #457 — the proposed L-code must never be one a deleted row holds ──
  //
  // `storage_locations.label` is globally UNIQUE and soft-deletion does not
  // release it, while the proposal used to be computed over live rows only.
  // Deleting a location therefore walked the pre-filled code backwards onto the
  // one the deleted row still held, and accepting it failed on the database
  // index with no explanation. This is the exact cycle that broke the
  // accessibility spec's seed on every run after the first.
  // Story 21-6 (#713 item 2): this is the one spec that takes the proposed
  // code (the regression is about it); every other spec types its own, so
  // no parallel creation races it for the same code. Its names carry a
  // per-run suffix so a retry never finds the first attempt's rows.
  test("creating a location after deleting one reuses no code and succeeds", async ({
    page,
  }) => {
    const run = crypto.randomUUID().slice(0, 8);
    const firstName = `L457 First ${run}`;
    const secondName = `L457 Second ${run}`;
    await page.goto("/locations");

    // 1. Create, taking whatever the form proposes.
    await page.locator("summary").filter({ hasText: /add root|ajouter/i }).click();
    await page.locator("#new-name").fill(firstName);
    const firstCode = await page.locator("#new-lcode").inputValue();
    expect(firstCode).toMatch(/^L\d{4}$/);
    await page.locator("#add-root-submit").click();

    const firstRow = page
      .locator(ROW)
      .filter({ hasText: firstName })
      .first();
    await expect(firstRow).toBeVisible({ timeout: 10000 });

    // 2. Delete it (soft delete — the row keeps its label).
    await firstRow.locator("button[data-modal-trigger]").first().click();
    await expect(page.locator("#modal-slot dialog[open]")).toBeVisible({ timeout: 5000 });
    await confirmModal(page);
    await expect(firstRow).toHaveCount(0, { timeout: 10000 });

    // 3. Create again. The proposal must have moved on, not back.
    await page.reload();
    await page.locator("summary").filter({ hasText: /add root|ajouter/i }).click();
    const secondCode = await page.locator("#new-lcode").inputValue();
    expect(
      secondCode,
      "the proposal must not hand back the code the deleted row still holds",
    ).not.toBe(firstCode);

    await page.locator("#new-name").fill(secondName);
    await page.locator("#add-root-submit").click();
    await expect(
      page.locator(ROW).filter({ hasText: secondName }).first(),
    ).toBeVisible({ timeout: 10000 });
  });

  // ─── Story 20-5 (#700) — a nested list with disclosure buttons ──────

  test("the disclosure button: native Tab order through the row, Enter and Space toggle it", async ({
    page,
  }) => {
    await createLocation(page, "LO-700-KeyParent", "L5705");
    await createChildLocation(page, "LO-700-KeyParent", "LO-700-KeyChild", "L5706");
    await page.goto("/locations");
    const pid = await idOf(page, "LO-700-KeyParent");
    const row = page.locator(`#tree-node-${pid} > div`);
    const toggle = page.locator(`#tree-toggle-${pid}`);
    const list = page.locator(`#tree-children-${pid}`);

    await expect(toggle).toHaveAccessibleName(
      /^(Locations inside|Emplacements dans) LO-700-KeyParent$/,
    );
    await expect(toggle).toHaveAttribute("aria-controls", `tree-children-${pid}`);
    await expect(toggle).toHaveAttribute("aria-expanded", "true");
    await expect(list).toBeVisible();

    // Tab walks the row in document order: button → link → add → edit → delete.
    await toggle.focus();
    await page.keyboard.press("Tab");
    await expect(row.locator(`a[href="/location/${pid}"]`)).toBeFocused();
    await page.keyboard.press("Tab");
    await expect(row.locator(`[data-locations-toggle="add-child-${pid}"]`)).toBeFocused();
    await page.keyboard.press("Tab");
    await expect(row.locator(`a[href="/locations/${pid}/edit"]`)).toBeFocused();
    await page.keyboard.press("Tab");
    await expect(row.locator("button[data-modal-trigger]")).toBeFocused();

    // Enter and Space on the native button; aria-expanded follows.
    await toggle.focus();
    await page.keyboard.press("Enter");
    await expect(toggle).toHaveAttribute("aria-expanded", "false");
    await expect(list).toBeHidden();
    await expect(toggle).toBeFocused();
    await page.keyboard.press("Space");
    await expect(toggle).toHaveAttribute("aria-expanded", "true");
    await expect(list).toBeVisible();
    await expect(rowOf(page, "LO-700-KeyChild")).toBeVisible();
  });

  test("a collapsed parent stays collapsed across a reload", async ({ page }) => {
    await createLocation(page, "LO-700-KeepParent", "L5707");
    await createChildLocation(page, "LO-700-KeepParent", "LO-700-KeepChild", "L5708");
    await page.goto("/locations");
    const pid = await idOf(page, "LO-700-KeepParent");
    const toggle = page.locator(`#tree-toggle-${pid}`);
    const list = page.locator(`#tree-children-${pid}`);

    await toggle.click();
    await expect(toggle).toHaveAttribute("aria-expanded", "false");
    await expect(list).toBeHidden();

    await page.reload();
    await expect(toggle).toHaveAttribute("aria-expanded", "false");
    await expect(list).toBeHidden();
    await expect(page.locator(`#tree-node-${pid}`)).toBeVisible();
  });

  test("deleting a parent's last child updates the parent without a reload", async ({ page }) => {
    await createLocation(page, "LO-700-LastParent", "L5709");
    await createChildLocation(page, "LO-700-LastParent", "LO-700-LastChild", "L5710");
    await page.goto("/locations");
    const pid = await idOf(page, "LO-700-LastParent");
    const cid = await idOf(page, "LO-700-LastChild");
    await expect(page.locator(`#tree-icon-${pid}`)).toHaveText("📁");
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    await page.evaluate(() => ((window as any).__noReload = true));

    const dialog = page.locator("#modal-slot dialog[open]");
    await page.locator(`#tree-node-${cid} > div button[data-modal-trigger]`).click();
    await expect(dialog).toBeVisible({ timeout: 5000 });
    await confirmModal(page);
    await expect(dialog).toHaveCount(0, { timeout: 5000 });

    await expect(page.locator(`#tree-node-${cid}`)).toHaveCount(0);
    await expect(page.locator(`#tree-node-${pid} > div .tree-toggle`)).toHaveCount(0);
    await expect(page.locator(`#tree-children-${pid}`)).toHaveCount(0);
    await expect(page.locator(`#tree-icon-${pid}`)).toHaveText("📍");
    // Rule #21 — focus on the parent's link, as in 19-1.
    await expect(page.locator(`#tree-node-${pid} > div > a[href="/location/${pid}"]`)).toBeFocused();
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    expect(await page.evaluate(() => (window as any).__noReload)).toBe(true);

    // A parent keeping another child keeps its button and its list.
    await createLocation(page, "LO-700-TwoParent", "L5711");
    await createChildLocation(page, "LO-700-TwoParent", "LO-700-TwoChildA", "L5712");
    await createChildLocation(page, "LO-700-TwoParent", "LO-700-TwoChildB", "L5713");
    await page.goto("/locations");
    const pid2 = await idOf(page, "LO-700-TwoParent");
    const aid = await idOf(page, "LO-700-TwoChildA");
    await page.locator(`#tree-node-${aid} > div button[data-modal-trigger]`).click();
    await expect(dialog).toBeVisible({ timeout: 5000 });
    await confirmModal(page);
    await expect(dialog).toHaveCount(0, { timeout: 5000 });
    await expect(page.locator(`#tree-node-${aid}`)).toHaveCount(0);
    await expect(page.locator(`#tree-toggle-${pid2}`)).toHaveAttribute("aria-expanded", "true");
    await expect(page.locator(`#tree-children-${pid2}`)).toBeVisible();
    await expect(page.locator(`#tree-icon-${pid2}`)).toHaveText("📁");
    await expect(page.locator(`#tree-children-${pid2}`).locator(ROW).filter({ hasText: "LO-700-TwoChildB" })).toHaveCount(1);
  });

  test("the nested tree passes WCAG 2.2 AA, expanded and collapsed, with no tree role", async ({
    page,
  }) => {
    await createLocation(page, "LO-700-AxeRoot", "L5714");
    await createChildLocation(page, "LO-700-AxeRoot", "LO-700-AxeChild", "L5715");
    await createChildLocation(page, "LO-700-AxeChild", "LO-700-AxeGrandchild", "L5716");
    await page.goto("/locations");
    const pid = await idOf(page, "LO-700-AxeRoot");
    await expect(rowOf(page, "LO-700-AxeGrandchild")).toBeVisible();
    await expect(
      page.locator('[role="tree"], [role="treeitem"], [role="group"]'),
    ).toHaveCount(0);

    for (const state of ["expanded", "collapsed"]) {
      if (state === "collapsed") {
        await page.locator(`#tree-toggle-${pid}`).click();
        await expect(page.locator(`#tree-toggle-${pid}`)).toHaveAttribute("aria-expanded", "false");
        await expect(page.locator(`#tree-children-${pid}`)).toBeHidden();
      }
      // Scoped to the tree: the page-wide "no tree role" check above stays.
      const results = await new AxeBuilder({ page })
        .include("#locations-tree")
        .withTags(WCAG_TAGS)
        .analyze();
      expect(
        results.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(" ")).join(", ")}`),
        `axe on /locations (${state})`,
      ).toEqual([]);
    }
  });
});
