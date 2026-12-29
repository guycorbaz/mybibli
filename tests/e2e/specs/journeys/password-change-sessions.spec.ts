/**
 * Story 23-14 — a new password signs the user out of the browsers that used
 * the old one, and leaves the administrator who changed it signed in.
 *
 * The account is this spec's own: the shared admin / librarian accounts keep
 * their password.
 */
import { test, expect } from "@playwright/test";
import { loginAs } from "../../helpers/auth";
import { expectHtmxProcessed } from "../../helpers/htmx";

test("a new password signs the user out elsewhere", async ({ page, browser }) => {
  const username = `pwc${Date.now()}${test.info().workerIndex}`;
  await loginAs(page, "admin");
  await page.goto("/admin?tab=users");
  const csrf = await page.evaluate(
    () => document.querySelector<HTMLMetaElement>('meta[name="csrf-token"]')?.content || "",
  );
  const created = await page.request.post("/admin/users", {
    form: { username, password: "first-password", role: "librarian", _csrf_token: csrf },
  });
  expect(created.status()).toBe(200);

  const other = await browser.newContext();
  try {
    const theirs = await other.newPage();
    const signIn = async (password: string) => {
      await theirs.goto("/login");
      await theirs.fill("#username", username);
      await theirs.fill("#password", password);
      await theirs.click("#login-submit");
    };
    await signIn("first-password");
    await expect(theirs).not.toHaveURL(/\/login/);
    await theirs.goto("/borrowers");
    await expect(theirs).toHaveURL(/\/borrowers/);

    await page.goto("/admin?tab=users");
    const row = page.locator('tr[id^="admin-users-row-"]', { hasText: username });
    await row.locator('button[hx-get$="/edit"]').click();
    const form = page.locator("#admin-users-form-edit");
    await expectHtmxProcessed(form);
    await form.locator("#edit-password").fill("second-password");
    await form.locator("#edit-user-submit").click();
    await expect(form).toHaveCount(0);

    // Signed out there, still signed in here.
    await theirs.goto("/borrowers");
    await expect(theirs).toHaveURL(/\/login/);
    await page.goto("/admin?tab=users");
    await expect(page).toHaveURL(/\/admin/);

    // The old password no longer opens a session, the new one does.
    await signIn("first-password");
    await expect(theirs.getByRole("alert")).toContainText(
      /Invalid username or password|Nom d'utilisateur ou mot de passe invalide/i,
      { timeout: 15000 },
    );
    await signIn("second-password");
    await expect(theirs).not.toHaveURL(/\/login/);
  } finally {
    await other.close();
  }
});
