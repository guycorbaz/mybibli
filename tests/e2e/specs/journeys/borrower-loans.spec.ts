import { test, expect } from "@playwright/test";
import { loginAs } from "../../helpers/auth";
import { specIsbn } from "../../helpers/isbn";
import {
  createBorrower,
  createLoan,
  returnLoanFromBorrowerDetail,
  scanTitleAndVolume,
  borrowerIdByName,
} from "../../helpers/loans";
import { specVcode, slotName } from "../../helpers/vcode";

// CR #300: per-test unique ISBNs so the V-code scan never hits the
// phantom-volume confirmation modal (each test gets a fresh title).

test.describe("Borrower Detail & Loan History (Story 4-4)", () => {
  test.beforeEach(async ({ page }) => {
    await loginAs(page);
  });

  // AC1: Borrower detail shows active loans section
  test("borrower detail page shows active loans section", async ({ page }) => {
    await createBorrower(page, slotName("BL-Detail Borrower"));

    // Navigate to borrower detail
    await page.locator("tbody").getByText(slotName("BL-Detail Borrower")).click();
    await expect(page.locator("h1")).toContainText(slotName("BL-Detail Borrower"), {
      timeout: 3000,
    });

    // Active loans section should be visible (with empty state)
    await expect(page.locator("body")).toContainText(
      /Active loans|Prêts actifs/i,
      { timeout: 3000 },
    );
    await expect(page.locator("body")).toContainText(
      /no active loans|aucun prêt actif/i,
      { timeout: 3000 },
    );
  });

  // AC2: Loan details shown on borrower page
  test("borrower with loan shows loan details", async ({ page }) => {
    const vcode = specVcode("BL", 0);
    await createBorrower(page, slotName("BL-Loan Detail Borrower"));
    await scanTitleAndVolume(page, specIsbn("BL", 3), vcode);
    await createLoan(page, vcode, slotName("BL-Loan Detail Borrower"));

    // Navigate to borrower detail
    // Story 19-2: by id — the /borrowers list is paginated by name.
    await page.goto(`/borrower/${await borrowerIdByName(page, slotName("BL-Loan Detail Borrower"))}`);
    await expect(page.locator("h1")).toContainText(slotName("BL-Loan Detail Borrower"), {
      timeout: 3000,
    });

    // Should show the loan with volume label and title
    await expect(page.locator("body")).toContainText(vcode, { timeout: 5000 });

    // Should show Return button — story 10-3 scope to tbody so the
    // desktop-table copy (visible at default viewport) is asserted.
    const returnBtn = page.locator(
      'tbody button:has-text("Return"), tbody button:has-text("Retourner")',
    );
    await expect(returnBtn.first()).toBeVisible({ timeout: 3000 });
  });

  // AC3: Return loan from borrower detail
  test("return loan from borrower detail → loan disappears", async ({ page }) => {
    const vcode = specVcode("BL", 1);
    await createBorrower(page, slotName("BL-Return Detail Borrower"));
    await scanTitleAndVolume(page, specIsbn("BL", 4), vcode);
    await createLoan(page, vcode, slotName("BL-Return Detail Borrower"));

    // Navigate to borrower detail
    // Story 19-2: by id — the /borrowers list is paginated by name.
    await page.goto(`/borrower/${await borrowerIdByName(page, slotName("BL-Return Detail Borrower"))}`);
    await expect(page.locator("#active-loans-section")).toContainText(vcode, {
      timeout: 5000,
    });

    // Return via the canonical helper
    await returnLoanFromBorrowerDetail(page, vcode);

    // Reload the borrower detail page and verify the empty state
    await page.reload();
    const activeLoans = page.locator("#active-loans-section");
    await expect(activeLoans).not.toContainText(vcode, { timeout: 5000 });
    await expect(activeLoans).toContainText(
      /no active loans|aucun prêt actif/i,
      { timeout: 3000 },
    );
  });

  // Smoke test: full lifecycle
  test("smoke: login → create borrower → lend → detail → return → verify", async ({
    context,
    page,
  }) => {
    const vcode = specVcode("BL", 2);
    await context.clearCookies();

    // Real login via shared helper (Foundation Rule #7)
    await loginAs(page);

    // Create borrower + title + volume + loan
    await createBorrower(page, slotName("BL-Smoke Detail Borrower"));
    await scanTitleAndVolume(page, specIsbn("BL", 5), vcode);
    await createLoan(page, vcode, slotName("BL-Smoke Detail Borrower"));

    // Navigate to borrower detail — should see loan
    // Story 19-2: by id — the /borrowers list is paginated by name.
    await page.goto(`/borrower/${await borrowerIdByName(page, slotName("BL-Smoke Detail Borrower"))}`);
    const activeLoans = page.locator("#active-loans-section");
    await expect(activeLoans).toContainText(vcode, { timeout: 5000 });

    // Return from detail page
    await returnLoanFromBorrowerDetail(page, vcode);

    // Reload and verify
    await page.reload();
    await expect(page.locator("#active-loans-section")).not.toContainText(
      vcode,
      { timeout: 5000 },
    );
  });
});
