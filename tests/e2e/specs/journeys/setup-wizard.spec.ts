/**
 * Story 8-8 — First-launch setup wizard E2E (smoke + resume).
 *
 * **Why this spec is gated by MYBIBLI_SETUP_E2E.**
 * Every other Playwright spec in this suite assumes a seeded DB with
 * an admin user, and the test stack pins `MYBIBLI_SKIP_SETUP=1` so the
 * gate middleware never fires. The wizard's smoke test must do the
 * opposite — start from an empty DB *without* the bypass — so it has
 * to run against a sibling container.
 *
 * Two ways to run it locally:
 *
 *   # 1) Spawn the test stack with the wizard override, which unsets
 *   #    both MYBIBLI_SKIP_SETUP and MYBIBLI_SEED_DEV_USERS. The seed
 *   #    gate then clears the seeded users at boot — no SQL wipe by
 *   #    hand (issue #480), which is also what this spec now asserts.
 *   docker compose -f tests/e2e/docker-compose.test.yml \
 *       -f tests/e2e/docker-compose.wizard.yml up -d --build --wait
 *   cd tests/e2e && MYBIBLI_SETUP_E2E=1 \
 *       npx playwright test specs/journeys/setup-wizard.spec.ts
 *
 *   # 2) Run cargo run locally against a clean DB on port 8080.
 *   MYBIBLI_SETUP_E2E=1 npx playwright test specs/journeys/setup-wizard.spec.ts
 *
 * The CI job that wires the wizard stack is `e2e-wizard` in
 * `.github/workflows/_gates.yml`.
 */
import { test, expect } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";

const SETUP_E2E_GATED = process.env.MYBIBLI_SETUP_E2E !== "1";

// WCAG tag sets shared with `accessibility-full.spec.ts`. Story 10-5
// (closes #162) adds a `/setup` axe check on Step 1, since the gate
// predicate requires an empty users table that only the wizard CI lane
// (this spec's lane) provides.
const WCAG_TAGS = ["wcag2a", "wcag2aa", "wcag22aa"];

// Issue #480 — the session token planted by
// `migrations/20260329000002_seed_dev_user.sql`. Published in
// CLAUDE.md, in the E2E helpers and in the git history, so a fresh
// production install must not carry the row.
const DEV_SESSION_TOKEN = "ZGV2ZGV2ZGV2ZGV2ZGV2ZGV2ZGV2ZGV2ZGV2ZGV2ZGV2";

test.describe("Story 8-8 — First-launch setup wizard", () => {
  test.skip(
    SETUP_E2E_GATED,
    "Set MYBIBLI_SETUP_E2E=1 and run against a stack WITHOUT MYBIBLI_SKIP_SETUP and a clean users table. See spec header for runbook.",
  );

  test("smoke: anonymous browser → wizard → first scan", async ({ page, browser, baseURL }) => {
    // Pin EN cookie before the first navigation so all assertions match
    // English strings deterministically (story 8-8 i18n note).
    await page.context().addCookies([
      { name: "lang", value: "en", url: baseURL ?? "http://localhost:8080" },
    ]);

    // Step 1: redirect from any app route to /setup.
    await page.goto("/catalog");
    await expect(page).toHaveURL(/\/setup$/);

    // Story 22-8 (#773): the progress dots are named in the reader's
    // locale, from one key per state (here English, the `lang` cookie).
    await expect(page.locator('[aria-current="step"]')).toHaveAttribute("aria-label", /^Step 1: .+ \(current\)$/);
    await expect(page.locator('nav [role="img"]').nth(1)).toHaveAttribute("aria-label", /^Step 2: .+ \(upcoming\)$/);

    // Story 10-5 — axe-clean assertion on the live wizard. Runs before
    // any form fills so the test exercises the as-rendered admin step.
    {
      const results = await new AxeBuilder({ page })
        .withTags(WCAG_TAGS)
        .analyze();
      const summary = results.violations.map((v) => ({
        rule: v.id,
        impact: v.impact,
        targets: v.nodes.slice(0, 3).map((n) => n.target.join(" ")),
      }));
      expect(
        results.violations,
        `/setup (Step 1): ${results.violations.length} WCAG violation(s):\n${JSON.stringify(summary, null, 2)}`,
      ).toEqual([]);
    }

    // Fill admin form.
    await page.fill('input[name="username"]', "wizard_admin");
    await page.fill('input[name="password"]', "wizard_pass_8chars");
    await page.click('button[type="submit"][name="_back"][value="0"]');

    // The administrator exists now: another browser is sent to the login page,
    // while this one, signed in by Step 1, goes on.
    const other = await browser.newContext({ baseURL: baseURL ?? "http://localhost:8080" });
    const visitor = await other.newPage();
    await visitor.goto("/setup");
    await expect(visitor).toHaveURL(/\/login\?next=%2Fsetup$/);
    await expect(visitor.locator('input[name="username"]')).toHaveValue("");
    await other.close();

    // Step 2 — provider keys (skip everything, hit Next).
    await expect(page).toHaveURL(/\/setup$/);
    await expect(page.locator("h1")).toContainText(/Step 2/i);
    await page.click('button[type="submit"][name="_back"][value="0"]');

    // Step 3 — preferences. #815: the reader's language (EN, from the `lang`
    // cookie) is pre-selected, not the seeded French; it is kept as is.
    await expect(page.locator("h1")).toContainText(/Step 3/i);
    await expect(page.locator('input[name="default_language"][value="en"]')).toBeChecked();
    await page.fill('input[name="overdue_threshold_days"]', "21");
    await page.click('button[type="submit"][name="_back"][value="0"]');

    // Step 4 — recap.
    await expect(page.locator("h1")).toContainText(/Step 4/i);
    await expect(page.locator("dl")).toContainText("wizard_admin");
    await expect(page.locator("dl")).toContainText("21");
    await expect(page.locator("dl")).toContainText("English");

    // Complete setup → redirect to /catalog.
    await page.click('button[type="submit"][name="_back"][value="0"]');
    await expect(page).toHaveURL(/\/catalog$/, { timeout: 10000 });

    // /setup is dead — single-use property.
    const resp = await page.request.get("/setup");
    expect(resp.status()).toBe(404);

    // Story 23-3 (#819): the starting data is in the chosen language, the
    // default genre included.
    await page.goto("/admin?tab=reference_data");
    for (const [list, names] of [
      ["#admin-ref-genres-list", ["Novel", "Comics", "Uncategorized"]],
      ["#admin-ref-roles-list", ["Author", "Translator"]],
      ["#admin-ref-node-types-list", ["Room", "Shelf"]],
    ] as const) {
      for (const name of names) {
        await expect(page.locator(list).getByText(name, { exact: true })).toBeVisible();
      }
    }
    await expect(page.locator("#admin-ref-genres-list").getByText("Roman", { exact: true })).toHaveCount(0);

    // Issue #480 — a fresh install must leave no seed artefact behind.
    // This lane is the only one where the gate actually runs (every
    // other spec pins MYBIBLI_SEED_DEV_USERS=1), so the two checks
    // below live here.

    // 1) Nothing restorable in the Trash. Until v1.18.0 the gate
    //    soft-deleted `admin` and `librarian`, which left them sitting
    //    in this panel behind a Restore button — one click from a live
    //    administrator whose password is published in SECURITY.md.
    await page.goto("/admin?tab=trash");
    await expect(page.locator("#admin-trash-panel")).toContainText(
      /No deleted items|Aucun élément supprimé/i,
    );

    // 2) The seeded session token no longer authenticates: the gate
    //    deletes the row, so presenting the published cookie leaves the
    //    visitor anonymous and /admin bounces to the login page.
    await page.context().addCookies([
      {
        name: "session",
        value: DEV_SESSION_TOKEN,
        url: baseURL ?? "http://localhost:8080",
      },
    ]);
    await page.goto("/admin");
    await expect(page).toHaveURL(/\/login/);
  });

  // Note: the original "resume after browser close" test was removed
  // post-merge of story 8-8 review pass-1. It fundamentally cannot
  // coexist in the same Playwright spec as the smoke test above —
  // both want a pristine `users` table to start, but the smoke test
  // completes the wizard and locks `/setup` into 404 single-use mode.
  // Running them in parallel races on shared DB state; running them
  // serially leaves the second test with no clean baseline to reset
  // to. The CI's `e2e-wizard` lane wipes users/sessions ONCE before
  // the spec, not between tests, so multi-test isolation requires
  // either a TEST_MODE-gated wipe endpoint (out of scope) or
  // dropping a test.
  //
  // **Coverage-equivalent**: the server-side resume property is
  // covered by `tests/setup_wizard.rs::full_happy_path_step_1_through_login`,
  // which walks Step 1 → 2 → 3 → /setup/complete → /setup is 404 →
  // POST /login works. The resume test's specific assertion ("a
  // fresh browser context with NO cookies still resolves to the
  // correct step") is a property of the resolver itself, not of any
  // client-side state — the resolver in `services::setup::resolve_step`
  // never reads cookies, so the integration test's GET /setup
  // (with new admin's cookie OR with no cookie at all) exercises
  // the same code path.
});
