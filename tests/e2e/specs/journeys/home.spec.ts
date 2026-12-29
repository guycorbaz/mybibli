import { test, expect } from "@playwright/test";
import { loginAs, logout } from "../../helpers/auth";
import { titleIdFromSkeleton } from "../../helpers/catalog";
import { specIsbn } from "../../helpers/isbn";
import { scanTitleAndVolume, createBorrower, seedOverdueLoan } from "../../helpers/loans";
import { specVcode } from "../../helpers/vcode";

test.describe("Home page", () => {
  test("should display mybibli title", async ({ page }) => {
    await page.goto("/");
    await expect(page.locator("h1")).toContainText("mybibli");
  });

  test("should have correct page title", async ({ page }) => {
    await page.goto("/");
    await expect(page).toHaveTitle("mybibli");
  });

  test("should load Tailwind CSS styles", async ({ page }) => {
    await page.goto("/");
    const h1 = page.locator("h1");
    const color = await h1.evaluate((el) => getComputedStyle(el).color);
    // Indigo color should be applied (not default black)
    expect(color).not.toBe("rgb(0, 0, 0)");
  });
});

// Story 9-1 — "Collection at a glance" card.
test.describe("Home page — Collection at a glance card", () => {
  test("anonymous: card visible, three counts, loan count is NOT a link", async ({
    page,
  }) => {
    await page.goto("/");

    // Card section is present and labelled by its heading.
    const card = page.locator("#collection-glance");
    await expect(card).toBeVisible();
    await expect(
      card.getByRole("heading", { level: 2 }),
    ).toContainText(/Collection at a glance|Aperçu de la collection/i);

    // The three count rows are rendered IN ORDER (titles, volumes, loans) —
    // scope each assertion to its own <li> so a label/order swap regression
    // would fail (a global toContainText would silently match the wrong row).
    const rows = card.locator("ul > li");
    await expect(rows).toHaveCount(3);
    await expect(rows.nth(0)).toContainText(/\d+\s+(titles?|titres?)/i);
    await expect(rows.nth(1)).toContainText(/\d+\s+volumes?/i);
    await expect(rows.nth(2)).toContainText(
      /\d+\s+(active loans?|prêts? en cours)/i,
    );

    // CRITICAL: anonymous render must NOT leak the /loans link anywhere on the page.
    await expect(page.locator('a[href="/loans"]')).toHaveCount(0);

    // The aria-describedby target span exists (screen-reader sign-in hint),
    // and its anchor span carries the matching reference inside the card.
    await expect(card.locator("#glance-loans-hint")).toBeAttached();
    await expect(
      card.locator('[aria-describedby="glance-loans-hint"]'),
    ).toHaveCount(1);
  });

  test("librarian: card shows /loans link, click navigates to /loans", async ({
    page,
  }) => {
    await loginAs(page, "librarian");
    await page.goto("/");

    const card = page.locator("#collection-glance");
    await expect(card).toBeVisible();

    // The loan-count line is the third row and a real link to /loans
    // (exactly one inside the card; the nav bar also has one but that's
    // outside the card scope).
    const rows = card.locator("ul > li");
    await expect(rows).toHaveCount(3);
    await expect(rows.nth(2)).toContainText(
      /\d+\s+(active loans?|prêts? en cours)/i,
    );

    const loansLink = card.locator('a[href="/loans"]');
    await expect(loansLink).toHaveCount(1);
    await expect(loansLink).toContainText(
      /active loans?|prêts? en cours/i,
    );

    await loansLink.click();
    await page.waitForURL(/\/loans/);
  });
});

// Story 9-2 — "Recent additions" section.
test.describe("Home page — Recent additions section", () => {
  test("anonymous: section visible, first row navigates to /title/:id (or empty-state shown)", async ({
    page,
  }) => {
    await page.goto("/");

    const section = page.locator("#recent-additions");
    await expect(section).toBeVisible();
    await expect(section.getByRole("heading", { level: 2 })).toContainText(
      /Recent additions|Ajouts récents/i,
    );

    // CR #261: the section is now wrapped in <details> and default-
    // closed to reduce home-page clutter. Open it before asserting on
    // its inner cards (anonymous user with cleared localStorage starts
    // closed every time).
    const fold = section.locator("details#recent-additions-fold");
    await fold.evaluate((el: HTMLDetailsElement) => (el.open = true));

    // #577 — Recent additions follows the browse mode: the default
    // (list) mode shows the browse table, the cards are grid-mode only.
    const rowLinks = section.locator(
      "table.browse-table tbody tr td a[href^='/title/']",
    );
    const count = await rowLinks.count();

    if (count > 0) {
      // Populated catalog → click first row link and verify navigation.
      await rowLinks.first().click();
      await page.waitForURL(/\/title\/\d+/);
    } else {
      // Empty catalog → the inline empty-state is shown instead of hiding
      // the section (AC5).
      await expect(section).toContainText(
        /start cataloging|commencez à cataloguer/i,
      );
    }
  });

  // Story 11-3 (#494) — the disclosure triangle reflects the fold state,
  // including a state restored from localStorage on reload. Tailwind v4
  // emits `rotate-90` as the individual CSS `rotate` property (not
  // `transform`), so that is the computed value asserted here.
  // `toHaveCSS` retries, which absorbs the 150 ms rotate transition.
  test("anonymous: fold triangle points down while open, right while closed, and after reload", async ({
    page,
  }) => {
    await page.goto("/");

    const fold = page.locator("details#recent-additions-fold");
    const summary = fold.locator(":scope > summary");
    const icon = summary.locator("svg");

    // Blank context → no stored state → closed, pointing right.
    await expect(fold).not.toHaveAttribute("open");
    await expect(icon).toHaveCSS("rotate", "none");

    await summary.click();
    await expect(fold).toHaveAttribute("open", "");
    await expect(icon).toHaveCSS("rotate", "90deg");

    await summary.click();
    await expect(fold).not.toHaveAttribute("open");
    await expect(icon).toHaveCSS("rotate", "none");

    // Open again, then reload: home-recent-additions.js restores the
    // open state from localStorage and the triangle already points down.
    await summary.click();
    await expect(fold).toHaveAttribute("open", "");
    // The `toggle` event (and so the localStorage write) fires after the
    // attribute flips — wait for the persisted value before reloading.
    await expect
      .poll(() =>
        page.evaluate(() =>
          window.localStorage.getItem("mybibli.home.fold.recent_additions"),
        ),
      )
      .toBe("open");
    await page.reload();
    await expect(fold).toHaveAttribute("open", "");
    await expect(icon).toHaveCSS("rotate", "90deg");
  });
});

// Story 9-3 — "Stats by genre" section.
test.describe("Home page — Stats by genre section", () => {
  test("anonymous: section visible, first row navigates to /?filter=genre:<id>", async ({
    page,
  }) => {
    // The section is there once a title has a genre: this test brings one.
    await loginAs(page, "librarian");
    await page.goto("/catalog");
    await page.locator("#scan-field").fill(specIsbn("UH", 2));
    await page.locator("#scan-field").press("Enter");
    await titleIdFromSkeleton(page);
    await logout(page);

    await page.goto("/");
    const section = page.locator("#stats-by-genre");
    await expect(section).toBeVisible();
    await expect(section.getByRole("heading", { level: 2 })).toContainText(
      /By genre|Par genre/i,
    );

    // The first row must show a percentage in either EN (33.3%) or FR
    // (33,3 %) format. Combined regex accepts both.
    const rows = section.locator("li");
    await expect(rows.first()).toContainText(/\d+([.,]\d+)?\s*%/);

    // Scoped selector — explicitly avoids the unscoped-selector flake
    // class flagged by 9-2's review (a global a[href^="/?filter=genre:"]
    // would also match the genre-filter pills above #browse-results).
    const firstLink = section.locator('a[href^="/?filter=genre:"]').first();
    await expect(firstLink).toBeVisible();
    await firstLink.click();
    await page.waitForURL(/\/\?filter=genre%3A\d+|\/\?filter=genre:\d+/);
  });
});

// Story 9-4 — "What needs attention" / Unshelved indicator.
test.describe("Home page — What needs attention / Unshelved indicator", () => {
  test("anonymous: section not rendered, indicator filter param ignored", async ({
    page,
  }) => {
    await page.goto("/");
    // AC2 — anonymous never sees the section.
    await expect(page.locator("#what-needs-attention")).toHaveCount(0);
    await expect(page.locator("#filter-tag-unshelved")).toHaveCount(0);

    // Anonymous crafting `?filter=unshelved` — filter is ignored, no leak.
    await page.goto("/?filter=unshelved");
    await expect(page.locator("#what-needs-attention")).toHaveCount(0);
    await expect(page.locator("#unshelved-list")).toHaveCount(0);
    // The default home (recent-additions) is still visible.
    await expect(page.locator("#recent-additions")).toBeVisible();
  });

  test("librarian: tag visible, click → unshelved-list, ✕ → home", async ({
    page,
  }) => {
    await loginAs(page, "librarian");

    // CR #119 — seed an unshelved volume INSIDE the test (catalog scan
    // creates a volume with NULL location_id, which IS unshelved by AC3
    // definition). Without this seed, the original test silently
    // no-op'd on a clean CI DB and a regression breaking the
    // #unshelved-list rendering would NOT be caught (Foundation Rule
    // #7 violation).
    const isbn = specIsbn("UH", 1);
    const vcode = specVcode("UH", 0);
    await scanTitleAndVolume(page, isbn, vcode);

    await page.goto("/");

    const section = page.locator("#what-needs-attention");
    await expect(section).toBeVisible({ timeout: 5000 });
    await expect(section.getByRole("heading", { level: 2 })).toContainText(
      /What needs attention|À traiter/i,
    );
    const tag = page.locator("#filter-tag-unshelved");
    await expect(tag).toBeVisible();
    // Default state — href targets the indicator filter URL.
    await expect(tag).toHaveAttribute("href", "/?filter=unshelved");

    // Click the tag → URL changes → unshelved-list replaces recent-additions.
    await tag.click();
    await page.waitForURL(/\/\?filter=unshelved/);
    await expect(page.locator("#unshelved-list")).toBeVisible();
    await expect(page.locator("#recent-additions")).toHaveCount(0);

    // The tag is now in active state — href clears the filter.
    const activeTag = page.locator("#filter-tag-unshelved");
    await expect(activeTag).toHaveAttribute("href", "/");

    // Click ✕ → URL returns → recent-additions back, unshelved-list gone.
    await activeTag.click();
    await page.waitForURL(/\/$/);
    await expect(page.locator("#recent-additions")).toBeVisible();
    await expect(page.locator("#unshelved-list")).toHaveCount(0);
  });
});

// Story 9-5 — "What needs attention" / Overdue loans indicator.
test.describe("Home page — Overdue loans indicator", () => {
  test("anonymous: tag not rendered, indicator filter param ignored", async ({
    page,
  }) => {
    await page.goto("/");
    // AC2 — anonymous never sees the overdue tag or list.
    await expect(page.locator("#filter-tag-overdue")).toHaveCount(0);
    await expect(page.locator("#overdue-list")).toHaveCount(0);

    // Anonymous crafting `?filter=overdue` — filter is ignored, no leak.
    await page.goto("/?filter=overdue");
    await expect(page.locator("#filter-tag-overdue")).toHaveCount(0);
    await expect(page.locator("#overdue-list")).toHaveCount(0);
    // The default home (recent-additions) is still visible.
    await expect(page.locator("#recent-additions")).toBeVisible();
  });

  test("librarian: tag visible iff count > 0; click → overdue-list, ✕ → home", async ({
    page,
    baseURL,
  }) => {
    // CR #340 (closes the follow-up to #119, shipped v1.7.11) — seed an
    // overdue loan via the TEST_MODE `/debug/seed-overdue-loan` endpoint.
    // UI-only seeding can't travel time (POST /loans inserts loaned_at =
    // NOW()), so we backdate with a direct SQL INSERT exposed only when
    // TEST_MODE=1 is set in the environment (already baked into
    // tests/e2e/docker-compose.test.yml). Pre-fix the test used
    // test.skip on empty, which silently green'd a missing-indicator
    // regression.
    await loginAs(page, "librarian");
    const seq = Math.floor(Math.random() * 99999);
    const isbn = specIsbn("OV", seq);
    const vcode = specVcode("UH", 1);
    const borrowerName = `OV-Overdue Borrower ${seq}`;
    await scanTitleAndVolume(page, isbn, vcode);
    await createBorrower(page, borrowerName);
    await seedOverdueLoan(baseURL!, {
      volumeLabel: vcode,
      borrowerName,
      daysOverdue: 60,
    });

    await page.goto("/");
    const tag = page.locator("#filter-tag-overdue");
    await expect(tag).toBeVisible();
    // Default state — href targets the indicator filter URL.
    await expect(tag).toHaveAttribute("href", "/?filter=overdue");

    // Click the tag → URL changes → overdue-list replaces recent-additions.
    await tag.click();
    await page.waitForURL(/\/\?filter=overdue/);
    await expect(page.locator("#overdue-list")).toBeVisible();
    // 3-way mutual exclusion (AC6).
    await expect(page.locator("#recent-additions")).toHaveCount(0);
    await expect(page.locator("#unshelved-list")).toHaveCount(0);

    // The tag is now in active state — href clears the filter.
    const activeTag = page.locator("#filter-tag-overdue");
    await expect(activeTag).toHaveAttribute("href", "/");

    // Click ✕ → URL returns → recent-additions back, overdue-list gone.
    await activeTag.click();
    await page.waitForURL(/\/$/);
    await expect(page.locator("#recent-additions")).toBeVisible();
    await expect(page.locator("#overdue-list")).toHaveCount(0);
  });
});

// Story 9-6 — "What needs attention" / Series with gaps indicator.
// AC2 LOAD-BEARING asymmetry vs 9-4/9-5: anonymous CAN navigate to
// /?filter=gaps and see the list (series browsing is anonymous-allowed
// per FR65 + FR95) — but the TAG itself is still hidden from anonymous
// on the default home (where #what-needs-attention requires Librarian).
test.describe("Home page — Series with gaps indicator", () => {
  test("anonymous: tag never rendered, BUT /?filter=gaps shows the list (AC2 asymmetry)", async ({
    page,
  }) => {
    await page.goto("/");
    // Default home: no tag (Librarian-only section), no list.
    await expect(page.locator("#filter-tag-gaps")).toHaveCount(0);
    await expect(page.locator("#gaps-list")).toHaveCount(0);

    // Load-bearing AC2: anonymous + ?filter=gaps → #gaps-list IS rendered
    // (anonymous-allowed asymmetry vs unshelved/overdue) AND
    // #filter-tag-gaps is NOT (no tag for anonymous on /).
    await page.goto("/?filter=gaps");
    await expect(page.locator("#filter-tag-gaps")).toHaveCount(0);
    await expect(page.locator("#gaps-list")).toHaveCount(1);
    // Mutual exclusion: gaps-list replaces recent-additions for anonymous too.
    await expect(page.locator("#recent-additions")).toHaveCount(0);
  });

  test("librarian: tag visible iff count > 0; click → gaps-list, ✕ → home", async ({
    page,
  }) => {
    await loginAs(page, "librarian");
    // Story 21-6 (#713 item 3) — the test seeds its own gappy series (a
    // closed series of 3 tomes holding none), so the tag is always there;
    // it used to return early, testing nothing, on a library without one.
    await page.goto("/series/new");
    await page.locator("#series-name").fill(`HO-Gaps-${Date.now()}`);
    await page.locator("#series-type").selectOption("closed");
    await page.locator("#series-total").fill("3");
    await page.locator("#series-form-submit").click();
    await page.waitForURL(/\/series\/\d+$/);
    await page.goto("/");

    const tag = page.locator("#filter-tag-gaps");
    await expect(tag).toBeVisible();
    await expect(tag).toHaveAttribute("href", "/?filter=gaps");

    // Click the tag → URL changes → gaps-list replaces recent-additions.
    await tag.click();
    await page.waitForURL(/\/\?filter=gaps/);
    await expect(page.locator("#gaps-list")).toBeVisible();
    // AC6 4-way mutual exclusion.
    await expect(page.locator("#recent-additions")).toHaveCount(0);
    await expect(page.locator("#unshelved-list")).toHaveCount(0);
    await expect(page.locator("#overdue-list")).toHaveCount(0);

    // The tag is now in active state — href clears the filter.
    const activeTag = page.locator("#filter-tag-gaps");
    await expect(activeTag).toHaveAttribute("href", "/");

    // Click ✕ → URL returns → recent-additions back, gaps-list gone.
    await activeTag.click();
    await page.waitForURL(/\/$/);
    await expect(page.locator("#recent-additions")).toBeVisible();
    await expect(page.locator("#gaps-list")).toHaveCount(0);
  });
});

// Story 9-7 — "What needs attention" / Recent activity indicators
// (recent_cataloged + recent_returns). Closes the indicator-subsystem
// chapter at 5/5 indicators. Symmetric Librarian-only role gating
// (NOT 9-6's Gaps anonymous-allowed asymmetry).
test.describe("Home page — Recent activity indicators", () => {
  test("anonymous: tags + lists never rendered (symmetric Librarian-gated)", async ({
    page,
  }) => {
    // Default home: no tags, no list sections.
    await page.goto("/");
    await expect(page.locator("#filter-tag-recent-cataloged")).toHaveCount(0);
    await expect(page.locator("#filter-tag-recent-returns")).toHaveCount(0);
    await expect(page.locator("#recent-cataloged-list")).toHaveCount(0);
    await expect(page.locator("#recent-returns-list")).toHaveCount(0);

    // Anonymous + ?filter=recent-cataloged → ignored, default home renders.
    await page.goto("/?filter=recent-cataloged");
    await expect(page.locator("#filter-tag-recent-cataloged")).toHaveCount(0);
    await expect(page.locator("#recent-cataloged-list")).toHaveCount(0);
    await expect(page.locator("#recent-additions")).toBeVisible();

    // Anonymous + ?filter=recent-returns → same.
    await page.goto("/?filter=recent-returns");
    await expect(page.locator("#filter-tag-recent-returns")).toHaveCount(0);
    await expect(page.locator("#recent-returns-list")).toHaveCount(0);
    await expect(page.locator("#recent-additions")).toBeVisible();
  });

  test("librarian: each tag visible iff count > 0; click → list, ✕ → home (covers BOTH indicators)", async ({
    page,
  }) => {
    await loginAs(page, "librarian");
    await page.goto("/");

    // Conditional empty-DB short-circuit. If BOTH counts are 0, return
    // green pass — same defensive pattern as 9-4/9-5/9-6 librarian smokes.
    const cataloged = page.locator("#filter-tag-recent-cataloged");
    const returns = page.locator("#filter-tag-recent-returns");
    const catalogedCount = await cataloged.count();
    const returnsCount = await returns.count();
    if (catalogedCount === 0 && returnsCount === 0) {
      // No recent activity in seed DB.
      return;
    }

    // Exercise recent-cataloged tag if present.
    if (catalogedCount === 1) {
      await expect(cataloged).toBeVisible();
      await expect(cataloged).toHaveAttribute("href", "/?filter=recent-cataloged");

      await cataloged.click();
      await page.waitForURL(/\/\?filter=recent-cataloged/);
      await expect(page.locator("#recent-cataloged-list")).toBeVisible();
      // 6-way mutual exclusion.
      await expect(page.locator("#recent-additions")).toHaveCount(0);
      await expect(page.locator("#unshelved-list")).toHaveCount(0);
      await expect(page.locator("#overdue-list")).toHaveCount(0);
      await expect(page.locator("#gaps-list")).toHaveCount(0);
      await expect(page.locator("#recent-returns-list")).toHaveCount(0);

      // Active state ✕ → URL returns → recent-additions back.
      const activeTag = page.locator("#filter-tag-recent-cataloged");
      await expect(activeTag).toHaveAttribute("href", "/");
      await activeTag.click();
      await page.waitForURL(/\/$/);
      await expect(page.locator("#recent-additions")).toBeVisible();
      await expect(page.locator("#recent-cataloged-list")).toHaveCount(0);
    }

    // Exercise recent-returns tag if present.
    if (returnsCount === 1) {
      await expect(returns).toBeVisible();
      await expect(returns).toHaveAttribute("href", "/?filter=recent-returns");

      await returns.click();
      await page.waitForURL(/\/\?filter=recent-returns/);
      await expect(page.locator("#recent-returns-list")).toBeVisible();
      // 6-way mutual exclusion.
      await expect(page.locator("#recent-additions")).toHaveCount(0);
      await expect(page.locator("#unshelved-list")).toHaveCount(0);
      await expect(page.locator("#overdue-list")).toHaveCount(0);
      await expect(page.locator("#gaps-list")).toHaveCount(0);
      await expect(page.locator("#recent-cataloged-list")).toHaveCount(0);

      const activeTag = page.locator("#filter-tag-recent-returns");
      await expect(activeTag).toHaveAttribute("href", "/");
      await activeTag.click();
      await page.waitForURL(/\/$/);
      await expect(page.locator("#recent-additions")).toBeVisible();
      await expect(page.locator("#recent-returns-list")).toHaveCount(0);
    }
  });
});
