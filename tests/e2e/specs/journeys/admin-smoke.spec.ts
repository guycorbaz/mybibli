/**
 * Epic 8 smoke test — Admin page shell + Health tab (Story 8-1).
 *
 * Foundation Rule #7: MUST start from a blank browser context, use the real
 * `loginAs` helper (no DEV_SESSION_COOKIE), and exercise the epic's core
 * user journey end-to-end.
 *
 * Covers AC #1 (admin-only), AC #3 (Health content), AC #4 (tab accessibility),
 * AC #5 (HTMX tab switching + hx-push-url), AC #6 (librarian 403,
 * anonymous 303 → /login?next=%2Fadmin).
 *
 * Spec ID "AD" — no ISBNs generated (this spec creates no catalog rows).
 */
import { test, expect } from "@playwright/test";
import { confirmModal } from "../../helpers/modal";
import { loginAs, logout } from "../../helpers/auth";

test.describe("Epic 8 smoke — admin page shell + Health tab", () => {
  test("admin sees all 5 tabs, Health is default, HTMX swaps update URL + panel", async ({
    page,
  }) => {
    await page.context().clearCookies();
    await loginAs(page, "admin");

    // AC #1: direct nav to /admin renders the full page with the Health tab selected.
    const initial = await page.goto("/admin");
    expect(initial?.status()).toBe(200);
    await expect(page).toHaveURL(/\/admin$/);

    // AC #4: five tabs, i18n-aware matchers (EN + FR).
    const healthTab = page.getByRole("tab", { name: /Health|Santé/i });
    const usersTab = page.getByRole("tab", { name: /Users|Utilisateurs/i });
    const refTab = page.getByRole("tab", { name: /Reference data|Données de référence/i });
    const trashTab = page.getByRole("tab", { name: /Trash|Corbeille/i });
    const systemTab = page.getByRole("tab", { name: /System|Système/i });

    await expect(healthTab).toBeVisible();
    await expect(usersTab).toBeVisible();
    await expect(refTab).toBeVisible();
    await expect(trashTab).toBeVisible();
    await expect(systemTab).toBeVisible();

    // AC #4: Health is selected by default, others are not.
    await expect(healthTab).toHaveAttribute("aria-selected", "true");
    await expect(usersTab).toHaveAttribute("aria-selected", "false");
    await expect(trashTab).toHaveAttribute("aria-selected", "false");

    // AC #3: Health content — app version matches semver shape; DB version is
    // a MariaDB-style string; at least one entity count row + one provider row.
    await expect(page.locator("body")).toContainText(/\d+\.\d+\.\d+/);
    await expect(page.locator("body")).toContainText(/\d+\.\d+/);
    await expect(
      page.getByText(/Titles|Titres|Volumes|Contributors|Contributeurs/i).first(),
    ).toBeVisible();
    // Provider health table — at least one registered provider row. The
    // background ping task starts 10 s after boot, so Unknown is a passing
    // state (pre-ping default). Don't assert Reachable.
    await expect(
      page.getByText(/Reachable|Unreachable|Unknown|Inconnu|Accessible|Inaccessible|n\/a/i).first(),
    ).toBeVisible();

    // AC #5: click Users tab → HTMX swap updates URL + panel.
    await usersTab.click();
    await expect(page).toHaveURL(/\/admin\?tab=users$/);
    await expect(usersTab).toHaveAttribute("aria-selected", "true");
    await expect(healthTab).toHaveAttribute("aria-selected", "false");
    // Story 8-3 shipped the Users panel — assert on the localized heading
    // (not the old "8-2" stub literal that the panel no longer renders).
    await expect(page.locator("#panel-users")).toContainText(
      /User accounts|Comptes utilisateurs/i,
    );

    // Reference data — story 8-4 ships the four sub-sections.
    await refTab.click();
    await expect(page).toHaveURL(/\/admin\?tab=reference_data$/);
    await expect(refTab).toHaveAttribute("aria-selected", "true");
    await expect(
      page.getByRole("button", { name: /Add genre|Ajouter un genre/i }),
    ).toBeVisible();

    // Trash — story 8-7 ships real UI (heading "Trash bin (soft-deleted
    // items)" / "Corbeille (éléments supprimés)") replacing the old stub.
    await trashTab.click();
    await expect(page).toHaveURL(/\/admin\?tab=trash$/);
    await expect(trashTab).toHaveAttribute("aria-selected", "true");
    await expect(page.locator("#panel-trash")).toContainText(
      /Trash bin|Corbeille/i,
    );

    // System — stub points to a future story.
    await systemTab.click();
    await expect(page).toHaveURL(/\/admin\?tab=system$/);
    await expect(systemTab).toHaveAttribute("aria-selected", "true");
    await expect(page.locator("#panel-system")).toBeVisible();

    // Browser Back → previous tab (Trash). The popstate re-fetches /admin?tab=trash
    // as a full page render, so the Trash panel is selected again.
    await page.goBack();
    await expect(page).toHaveURL(/\/admin\?tab=trash$/);
    await expect(page.getByRole("tab", { name: /Trash|Corbeille/i })).toHaveAttribute(
      "aria-selected",
      "true",
    );
  });

  test("librarian is forbidden from /admin (403, not redirect)", async ({ page }) => {
    await page.context().clearCookies();
    await loginAs(page, "librarian");

    const resp = await page.goto("/admin");
    // AC #6 role split: authenticated-but-insufficient → 403, not 303.
    expect(resp?.status(), "librarian on /admin → 403 Forbidden").toBe(403);
    const body = await resp!.text();
    expect(body, "FeedbackEntry body renders i18n 403 message").toMatch(
      /access denied|accès refusé/i,
    );
  });

  test("anonymous user is redirected to /login?next=%2Fadmin", async ({ page }) => {
    await page.context().clearCookies();

    await page.goto("/admin");
    // AC #6 anonymous path: 303 → /login?next=%2Fadmin.
    await expect(page).toHaveURL(/\/login\?next=%2Fadmin$/);
    // The login form carries `next` as a hidden input so POST /login can
    // bounce back to /admin after credentials are accepted.
    await expect(page.locator('input[name="next"][value="/admin"]')).toHaveCount(1);
  });

  test("nav bar exposes /admin link only for admin role", async ({ page }) => {
    // Anonymous: no /admin link.
    await page.context().clearCookies();
    await page.goto("/catalog");
    await expect(page.locator('nav a[href="/admin"]')).toHaveCount(0);

    // Librarian: still no /admin link.
    await loginAs(page, "librarian");
    await page.goto("/catalog");
    await expect(page.locator('nav a[href="/admin"]')).toHaveCount(0);

    // Admin: the nav link appears in the desktop nav.
    await logout(page);
    await loginAs(page, "admin");
    await page.goto("/catalog");
    await expect(page.locator('nav a[href="/admin"]').first()).toBeVisible();
  });

  // ─── Story 9-14 — deactivate user via UX-DR8 Modal ────────────────────
  // Final migration in the hx-confirm → Modal chain (9.10 → 9.14).
  // ALLOWED_HX_CONFIRM_SITES = &[] post Epic 9.
  test("deactivate user via modal", async ({ page }) => {
    await page.context().clearCookies();
    await loginAs(page, "admin");

    // Seed a librarian user via the existing 8-3 admin handler. We can't
    // direct-DB-INSERT (no Playwright global-setup precedent in this
    // project), so go through POST /admin/users with the meta CSRF token
    // fetched from the rendered page.
    const username = `AU-Deact-${Date.now()}`;
    await page.goto("/admin?tab=users");
    const csrf = await page.evaluate(() => {
      return (
        document.querySelector<HTMLMetaElement>('meta[name="csrf-token"]')
          ?.content || ""
      );
    });
    const seedResp = await page.request.post("/admin/users", {
      form: {
        username,
        password: "deactivate-test-pw",
        role: "librarian",
        _csrf_token: csrf,
      },
    });
    if (!seedResp.ok()) {
      throw new Error(
        `seedLibrarianUser failed: ${seedResp.status()} ${await seedResp.text()}`,
      );
    }

    // Reload so the freshly-created user appears in the table.
    await page.goto("/admin?tab=users");
    const row = page.locator(`tr:has-text("${username}")`);
    await expect(row).toBeVisible();
    const deactivateBtn = row.getByRole("button", {
      name: /Deactivate|Désactiver/i,
    });

    // Paranoid lock: trigger button must NOT carry hx-confirm (the audit
    // also catches this at the templates layer, but assert at the
    // rendered-DOM level too for defense-in-depth — mirror of 9-12 / 9-13
    // review patches).
    await expect(deactivateBtn).not.toHaveAttribute("hx-confirm", /./);

    // Open modal → verify Cancel is default-focus → Escape closes.
    // Regression cover for the 9-10 focus-trap inheritance.
    await deactivateBtn.click();
    await expect(page.locator("#modal-slot dialog[open]")).toBeVisible();
    await expect(page.locator("[data-modal-default-focus]")).toBeFocused();
    await page.keyboard.press("Escape");
    await expect(page.locator("#modal-slot dialog[open]")).not.toBeVisible();

    // Reopen and confirm the actual deactivate.
    await deactivateBtn.click();
    await expect(page.locator("#modal-slot dialog[open]")).toBeVisible();
    await confirmModal(page);

    // Modal closes after 200 (modal.js htmx:afterRequest close-on-2xx
    // contract from 9-12 review patch P4).
    await expect(page.locator("#modal-slot dialog[open]")).not.toBeVisible();

    // Row swap: librarian row now shows Deactivated status + Reactivate
    // button (the existing 8-3 contract — preserved by this story).
    await expect(row).toContainText(/Deactivated|Désactivé/i);
    await expect(
      row.getByRole("button", { name: /Reactivate|Réactiver/i }),
    ).toBeVisible();

    // OOB feedback in #feedback-list (page-level OOB target).
    await expect(page.locator("#feedback-list")).toContainText(
      /deactivated|désactivé/i,
    );
  });
});
