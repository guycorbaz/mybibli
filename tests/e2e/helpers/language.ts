import { expect, type Browser } from "@playwright/test";
import { loginAs, type Role } from "./auth";

/**
 * Story 21-6 (#760) — put a seeded user's stored language back, from a
 * fresh browser context.
 *
 * `users.preferred_language` is one row per seeded user, shared by every
 * parallel spec that logs in as that user (it wins over `Accept-Language`
 * at each login). A spec that stores a language (`POST /language` while
 * logged in, or the language select) calls this in `afterAll`, so the
 * specs after it do not meet a user left in French (epic 20 retro B1).
 *
 * The seeded value is NULL — the context's `Accept-Language` then decides,
 * English for Playwright's default `en-US`. The application cannot store
 * NULL again, so the restore stores `en`, which reads the same for every
 * default context.
 */
export async function restoreUserLanguage(
  browser: Browser,
  role: Role,
  lang: "en" | "fr" = "en",
): Promise<void> {
  const ctx = await browser.newContext();
  try {
    const page = await ctx.newPage();
    await loginAs(page, role);
    const csrf = await page.locator('meta[name="csrf-token"]').getAttribute("content");
    expect(csrf, "an authenticated page carries a CSRF token").toBeTruthy();
    const response = await page.request.post("/language", {
      form: { _csrf_token: csrf!, lang, next: "/" },
      maxRedirects: 0,
    });
    expect(response.status(), `restoring ${role}'s language`).toBe(303);
  } finally {
    await ctx.close();
  }
}
