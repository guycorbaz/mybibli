/**
 * Story 21-7 (#699, #703) — a `session` cookie that names no row.
 *
 * The browser still sends a cookie, but its row is gone (purged, replayed,
 * forged): simulated by replacing the cookie with a random value — what the
 * server meets is the same, no live row for it. Since 21-7 such a request is
 * treated like a cookieless one (D8): no anonymous row, no cookie, the usual
 * "session expired" refusal. A page view, though, stores a row when it
 * embeds the CSRF token (D9) — so the login page reached afterwards works,
 * and a failed login answers with a row and its cookie (#703).
 *
 * Spec ID "SK" (specIsbn). Nothing it scans is ever created: every
 * state-changing request here is refused before its handler.
 */
import { test, expect, Page } from "@playwright/test";
import { loginAs } from "../../helpers/auth";
import { simulateScan } from "../../helpers/scanner";
import { specIsbn } from "../../helpers/isbn";

/** Replace the browser's `session` cookie with a value naming no row. */
async function killSessionCookie(page: Page): Promise<void> {
  const origin = new URL(page.url()).origin;
  const context = page.context();
  await context.clearCookies({ name: "session" });
  await context.addCookies([
    {
      name: "session",
      value: `dead-${Date.now()}-${Math.random().toString(36).slice(2)}`,
      url: origin,
      httpOnly: true,
      sameSite: "Lax",
    },
  ]);
}

async function sessionCookie(page: Page): Promise<string | undefined> {
  const cookies = await page.context().cookies();
  return cookies.find((c) => c.name === "session")?.value;
}

test.describe("Story 21-7 — a session cookie naming no row", () => {
  test("an HTMX action with a dead cookie says the session expired and keeps the page", async ({
    page,
  }) => {
    await page.context().clearCookies();
    await loginAs(page, "librarian");
    await page.goto("/catalog");
    await expect(page.locator("#scan-field")).toBeVisible();

    await killSessionCookie(page);
    const dead = await sessionCookie(page);
    await simulateScan(page, "#scan-field", specIsbn("SK", 1));

    await expect(
      page
        .locator("#feedback-list .feedback-entry")
        .filter({ hasText: /Session expired|Session expirée/i }),
    ).toBeVisible({ timeout: 10000 });
    await expect(page).toHaveURL(/\/catalog/);
    // The refusal set no cookie: the dead one is still there.
    expect(await sessionCookie(page)).toBe(dead);
  });

  test("a plain form with a dead cookie lands on the login page, which works again", async ({
    page,
  }) => {
    await page.context().clearCookies();
    await loginAs(page, "librarian");
    await page.goto("/catalog");

    await killSessionCookie(page);
    const dead = await sessionCookie(page);
    // The sidebar's logout button submits a plain POST form.
    await page.getByRole("button", { name: /Log out|Déconnexion/i }).click();

    await expect(page).toHaveURL(/\/login$/);
    await expect(page.locator("#login-submit")).toBeVisible();
    // The login page embeds a token, so it stored a row and replaced the
    // dead cookie (D9).
    const fresh = await sessionCookie(page);
    expect(fresh).toBeTruthy();
    expect(fresh).not.toBe(dead);

    // And signing in from it works.
    await loginAs(page, "librarian");
    await expect(page).not.toHaveURL(/\/login/);
  });

  test("a failed login with a dead or no cookie leaves a page whose language toggle works", async ({
    page,
  }) => {
    for (const variant of ["dead cookie", "no cookie"] as const) {
      await page.context().clearCookies();
      await page.goto("/login");
      if (variant === "dead cookie") {
        await killSessionCookie(page);
      } else {
        await page.context().clearCookies();
      }

      await page.fill("#username", "librarian");
      await page.fill("#password", "not-the-password");
      await page.click("#login-submit");
      await expect(
        page.getByText(/Invalid username or password|Nom d'utilisateur ou mot de passe invalide/),
      ).toBeVisible({ timeout: 15000 });
      expect(await sessionCookie(page), variant).toBeTruthy();

      // #703 — the next form on that page passes CSRF: the language changes.
      const lang = await page.locator("html").getAttribute("lang");
      const other = lang === "en" ? "fr" : "en";
      await page.locator("#lang-select").selectOption(other);
      await expect(page.locator("html"), variant).toHaveAttribute("lang", other);
      await expect(page, variant).toHaveURL(/\/login/);
    }
  });
});
