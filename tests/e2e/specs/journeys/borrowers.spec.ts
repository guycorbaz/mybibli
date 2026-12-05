import { test, expect } from "@playwright/test";
import { loginAs } from "../../helpers/auth";
import { borrowerIdByName, createBorrower } from "../../helpers/loans";
import { confirmModal } from "../../helpers/modal";
import { slotName } from "../../helpers/vcode";

test.describe("Borrower CRUD & Search (Story 4-1)", () => {
  test.beforeEach(async ({ page }) => {
    await loginAs(page);
  });

  // AC1: Borrowers list page
  test("navigate to /borrowers → see list or empty state", async ({
    page,
  }) => {
    await page.goto("/borrowers");
    await expect(page.locator("h1")).toContainText(/Borrowers|Emprunteurs/i);
  });

  // AC2: Create borrower
  test("create borrower → appears in list", async ({ page }) => {
    await page.goto("/borrowers");

    // Click Add borrower to show form
    // #470 — was getByText(/Add borrower|Ajouter/i), which matches TWO
    // elements once the page renders in French ("Ajouter un emprunteur" and
    // "Ajouter un nouveau titre") and fails strict mode. It only ever passed
    // because the librarian account was sometimes left in English by a
    // parallel language-toggle test — the very leak #470 fixed. The link has
    // a stable id; use it, per the selector policy in CLAUDE.md.
    await page.locator("#borrowers-show-add-form").click();
    await expect(page.locator("#new-name")).toBeVisible({ timeout: 3000 });

    // Fill in name and submit
    await page.locator("#new-name").fill(slotName("BW-Jean Dupont"));
    await page.locator("#new-email").fill("jean@example.com");
    await page.locator("#new-phone").fill("+33612345678");
    await page.locator('main button[type="submit"]').last().click();

    // Should redirect back to /borrowers with new borrower in list
    await expect(page).toHaveURL(/\/borrowers/, { timeout: 5000 });
    // Story 19-2: confirmed by id, not in the list (paginated by name).
    await page.goto(`/borrower/${await borrowerIdByName(page, slotName("BW-Jean Dupont"))}`);
    await expect(page.locator("h1")).toContainText(slotName("BW-Jean Dupont"));
  });

  // AC3: Borrower detail page
  test("click borrower name → detail page", async ({ page }) => {
    // Story 19-2: its own borrower, found on the list page that holds it
    // (Rule #23 — never "the first row", which belongs to whichever spec).
    const id = await createBorrower(page, slotName("0BW-Detail Borrower"));
    await page.goto("/borrowers");
    await page.locator(`tbody a[href="/borrower/${id}"]`).click();
    await expect(page.locator("h1")).toContainText(slotName("0BW-Detail Borrower"), { timeout: 3000 });
  });

  // AC4: Edit borrower
  test("edit borrower → changes saved", async ({ page }) => {
    // Story 19-2: its own borrower (Rule #23 — editing "the first row"
    // changed another spec's borrower).
    const id = await createBorrower(page, `BW-Phone Borrower ${Date.now()}`);
    await page.goto(`/borrower/${id}`);
    await expect(page.locator("h1")).toBeVisible({ timeout: 3000 });

    await page.getByRole("link", { name: /Edit borrower|Modifier l.emprunteur/i }).click();
    await expect(page.locator("#edit-name")).toBeVisible({ timeout: 3000 });

    // Modify phone
    await page.locator("#edit-phone").fill("+33699887766");
    await page.locator(`form[action="/borrower/${id}"] button[type="submit"]`).click();

    // Should redirect to detail page
    await expect(page.locator("body")).toContainText("+33699887766", {
      timeout: 5000,
    });
  });

  // AC6: Delete borrower with no active loans. Story 21-6 (#713 item 3):
  // the Delete button opens the UX-DR8 modal since story 9-10; the former
  // `isVisible()` branch never ran and the borrower was never deleted.
  test("delete borrower → removed from list", async ({ page }) => {
    const name = slotName("BW-Temp Borrower");
    const id = await createBorrower(page, name);
    await page.goto(`/borrower/${id}`);
    await expect(page.locator("h1")).toContainText(name);

    await page.locator("button[data-modal-trigger]").click();
    await expect(page.locator("#modal-slot dialog[open]")).toBeVisible({ timeout: 5000 });
    await confirmModal(page);
    await page.waitForURL(/\/borrowers(\?|$)/, { timeout: 10000 });

    // Gone: the search no longer finds it, its page no longer answers.
    const found = await page.request.get(`/borrowers/search?q=${encodeURIComponent(name)}`);
    expect(found.ok()).toBe(true);
    const rows = (await found.json()) as { id: number; name: string }[];
    expect(rows.filter((r) => r.name === name)).toHaveLength(0);
    expect((await page.request.get(`/borrower/${id}`)).status()).toBe(404);
  });

  // AC8: Nav bar has Borrowers link
  test("nav bar shows Borrowers link", async ({ page }) => {
    await page.goto("/borrowers");
    const navLink = page.locator('nav#sidebar a[href="/borrowers"]');
    await expect(navLink.first()).toBeVisible();
  });

  // Smoke test: full journey
  test("smoke: login → borrowers → create → edit → verify", async ({
    context,
    page,
  }) => {
    await context.clearCookies();

    // Login
    await page.goto("/login");
    await page.locator("#username").fill("admin");
    await page.locator("#password").fill("admin");
    await page.locator("#login-submit").click();
    await expect(page).toHaveURL(/\/catalog/, { timeout: 5000 });

    // Navigate to borrowers
    await page.goto("/borrowers");
    await expect(page.locator("h1")).toContainText(/Borrowers|Emprunteurs/i);

    // Create
    await page.locator("#borrowers-show-add-form").click();
    await page.locator("#new-name").fill(slotName("BW-Smoke Borrower"));
    await page.locator("#new-email").fill("smoke@test.com");
    await page.locator('main button[type="submit"]').last().click();
    await expect(page).toHaveURL(/\/borrowers/, { timeout: 5000 });
    // Into the detail, by id (story 19-2: the list is paginated by name).
    await page.goto(`/borrower/${await borrowerIdByName(page, slotName("BW-Smoke Borrower"))}`);
    await expect(page.locator("h1")).toContainText(slotName("BW-Smoke Borrower"));
  });
});
