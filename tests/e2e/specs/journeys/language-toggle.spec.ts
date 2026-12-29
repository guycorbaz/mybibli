/**
 * Story 7-3 — language selector E2E (German and Italian: #816).
 *
 * Journeys:
 *  1. Anonymous visitor — nav toggle, cookie persistence across navigation.
 *  2. Authenticated persistence — stored `users.preferred_language` survives
 *     logout + cookie clear + fresh login.
 *  3. German and Italian stored the same way (#816).
 *  4. Return-URL integrity — toggle preserves the current path + query string.
 *
 * Selector policy (per CLAUDE.md): prefer role/text selectors. The toggle
 * emits a `<select id="lang-select">` dropdown (v1.7.0 — was originally a
 * pair of `<button name="lang">` elements). Tests use `selectOption("en")`
 * which fires the `change` event picked up by
 * `mybibli.js::initAutoSubmitSelects`.
 */
import { test, expect, Page } from "@playwright/test";
import { loginAs, logout } from "../../helpers/auth";

// Pin the browser `Accept-Language` to `fr` for the whole describe block so
// the story-3 default (FR when no cookie is present) is exercised
// deterministically. Playwright otherwise defaults to the runner's OS locale,
// which can flip between `en-US`, `fr-FR`, etc. across CI machines.
test.use({ locale: "fr-FR", extraHTTPHeaders: { "Accept-Language": "fr" } });

/**
 * A librarian of the test's own, and its login. The stored language is a
 * column of `users`: on the seeded librarian, the parallel specs would read
 * their pages in the language stored here (#774).
 */
async function newLibrarian(page: Page): Promise<() => Promise<void>> {
  const username = `lang-${crypto.randomUUID().slice(0, 8)}`;
  const password = "language-816";
  await loginAs(page, "admin");
  const csrf = await page.locator('meta[name="csrf-token"]').getAttribute("content");
  const created = await page.request.post("/admin/users", {
    form: { username, password, role: "librarian", _csrf_token: csrf! },
  });
  expect(created.ok()).toBe(true);
  return async () => {
    await logout(page);
    await page.fill("#username", username);
    await page.fill("#password", password);
    await page.click("#login-submit");
    await page.waitForURL((url) => url.pathname !== "/login");
  };
}

test.describe("Story 7-3 — language toggle FR/EN", () => {
  test("anonymous user can toggle to EN and persist across navigation", async ({ page }) => {
    await page.context().clearCookies();

    // Accept-Language pinned to `fr` via `test.use` above → FR default.
    await page.goto("/catalog");
    await expect(page.locator("html")).toHaveAttribute("lang", "fr");
    // i18n-aware matcher (both sides accept a substring, per CLAUDE.md).
    await expect(page.getByRole("link", { name: /Catalogue/i }).first()).toBeVisible();

    // Click the EN toggle — full page reload, not HTMX swap.
    // v1.7.0 (CR #275 / #276) — the nav toggle is now a `<select>`
    // dropdown (4 langs). `selectOption("en")` fires the `change` event,
    // which `mybibli.js::initAutoSubmitSelects` listens for and submits
    // the parent form. Its id is `lang-select` (story 14-2: the only
    // copy — the sidebar's, which is the drawer below lg); the chromium
    // project runs at desktop viewport.
    await Promise.all([
      page.waitForLoadState("load"),
      page.locator("#lang-select").selectOption("en"),
    ]);

    await expect(page.locator("html")).toHaveAttribute("lang", "en");
    await expect(page.getByRole("link", { name: /Catalog/i }).first()).toBeVisible();

    const cookies = await page.context().cookies();
    const langCookie = cookies.find((c) => c.name === "lang");
    expect(langCookie?.value).toBe("en");

    // Navigate to /series — EN persists (cookie-based).
    await page.goto("/series");
    await expect(page.locator("html")).toHaveAttribute("lang", "en");
  });

  test("authenticated preference survives logout + cookie clear", async ({ page }) => {
    const login = await newLibrarian(page);
    await login();
    await expect(page.locator("html")).toHaveAttribute("lang", "fr");

    // Toggle to EN while authenticated — the handler persists to
    // `users.preferred_language` AND sets the cookie.
    // v1.7.0 (CR #275 / #276) — the nav toggle is now a `<select>`
    // dropdown (4 langs). `selectOption("en")` fires the `change` event,
    // which `mybibli.js::initAutoSubmitSelects` listens for and submits
    // the parent form. Its id is `lang-select` (story 14-2: the only
    // copy — the sidebar's, which is the drawer below lg); the chromium
    // project runs at desktop viewport.
    await Promise.all([
      page.waitForLoadState("load"),
      page.locator("#lang-select").selectOption("en"),
    ]);
    await expect(page.locator("html")).toHaveAttribute("lang", "en");

    // Back in from a blank context (`logout()` clears the cookies):
    // Accept-Language is FR, but the stored preference is EN — the login
    // handler must emit a `lang=en` cookie from the DB row.
    await login();
    await page.goto("/catalog");
    await expect(page.locator("html")).toHaveAttribute("lang", "en");
  });

  // #816 — German and Italian were kept in the browser's cookie only.
  test("a user's choice of German or Italian comes back at the next login", async ({ page }) => {
    const login = await newLibrarian(page);
    await login();
    for (const lang of ["de", "it"]) {
      await page.locator("#lang-select").selectOption(lang);
      await expect(page.locator("html")).toHaveAttribute("lang", lang);
      await login();
      await page.goto("/catalog");
      await expect(page.locator("html")).toHaveAttribute("lang", lang);
    }
  });

  test("toggle preserves current path and query string", async ({ page }) => {
    await page.context().clearCookies();

    await page.goto("/catalog?q=tintin&sort=title");
    await expect(page.locator("html")).toHaveAttribute("lang", "fr");

    // v1.7.0 (CR #275 / #276) — the nav toggle is now a `<select>`
    // dropdown (4 langs). `selectOption("en")` fires the `change` event,
    // which `mybibli.js::initAutoSubmitSelects` listens for and submits
    // the parent form. Its id is `lang-select` (story 14-2: the only
    // copy — the sidebar's, which is the drawer below lg); the chromium
    // project runs at desktop viewport.
    await Promise.all([
      page.waitForLoadState("load"),
      page.locator("#lang-select").selectOption("en"),
    ]);

    // Parse the URL and pin the exact guarantees from AC 18: path must be
    // `/catalog`, both query params must round-trip unchanged, and crucially
    // no `?lang=` leaked into the URL (which would override the cookie on
    // every future request).
    const parsed = new URL(page.url());
    expect(parsed.pathname).toBe("/catalog");
    expect(parsed.searchParams.get("q")).toBe("tintin");
    expect(parsed.searchParams.get("sort")).toBe("title");
    expect(parsed.searchParams.has("lang")).toBe(false);
    await expect(page.locator("html")).toHaveAttribute("lang", "en");
  });
});
