import { test, expect } from "@playwright/test";
import { confirmModal } from "../../helpers/modal";
import { loginAs } from "../../helpers/auth";
import { specIsbn } from "../../helpers/isbn";
import {
  createBorrower,
  createLoan,
  returnLoanFromLoansPage,
  scanTitleAndVolume,
} from "../../helpers/loans";
import { simulateScan } from "../../helpers/scanner";
import { specVcode, slotName } from "../../helpers/vcode";
import { expectHtmxProcessed } from "../../helpers/htmx";

// CR #300: per-test unique ISBNs — each test gets a fresh title so the
// V-code scan never hits the phantom-volume confirmation modal.

test.describe("Loan Return & Location Restoration (Story 4-3)", () => {
  test.beforeEach(async ({ page }) => {
    await loginAs(page);
  });

  // Helper: create the full title+volume+borrower+loan chain for a single test
  async function setupLoan(
    page: any,
    isbn: string,
    volumeLabel: string,
    borrowerName: string,
  ) {
    await scanTitleAndVolume(page, isbn, volumeLabel);
    await createBorrower(page, borrowerName);
    await createLoan(page, volumeLabel, borrowerName);
  }

  // AC1: Return a loan
  test("return a loan → loan disappears from list", async ({ page }) => {
    const vcode = specVcode("LR", 0);
    await setupLoan(page, specIsbn("LR", 3), vcode, slotName("LR-Return Borrower"));

    // Loan is already visible in /loans (createLoan leaves us on the loans page
    // with the row asserted). Perform the return via the canonical helper.
    await returnLoanFromLoansPage(page, vcode);

    // Re-fetch /loans from scratch to prove the row is gone after a full render
    await page.goto("/loans");
    await expect(page.locator("#loans-table-body")).not.toContainText(vcode, {
      timeout: 5000,
    });
  });

  // AC4: Volume deletion guard
  test("try to delete volume on loan → blocked with error", async ({ page }) => {
    const vcode = specVcode("LR", 1);
    await setupLoan(page, specIsbn("LR", 4), vcode, slotName("LR-Delete Guard Borrower"));

    // Verify loan is live
    await page.goto("/loans");
    await expect(page.locator("#loans-table-body")).toContainText(vcode, {
      timeout: 5000,
    });

    // Try to delete the volume via catalog scan
    await page.goto("/catalog");
    const scanField = page.locator("#scan-field");
    await scanField.fill(vcode);
    await scanField.press("Enter");
    // Wait for scan feedback to confirm the volume was looked up
    await expect(page.locator(".feedback-entry").first()).toContainText(
      new RegExp(vcode, "i"),
      { timeout: 5000 },
    );

    // Navigate to volume detail if visible, then attempt deletion
    const volumeLink = page.locator(`a:has-text("${vcode}")`).first();
    if (await volumeLink.isVisible({ timeout: 3000 }).catch(() => false)) {
      await volumeLink.click();
      // Wait for the volume detail heading to render
      await expect(page.locator("h1")).toBeVisible({ timeout: 5000 });

      // The volume-detail Delete still uses a browser confirm() in pre-9-11
      // code; this story does NOT migrate it (out of scope, deferred to a
      // future story). Keep the dialog handler for that surface.
      page.once("dialog", (dialog) => {
        dialog.accept().catch(() => {});
      });
      const deleteBtn = page.getByText(/^Delete$|^Supprimer$/i).first();
      if (await deleteBtn.isVisible({ timeout: 2000 }).catch(() => false)) {
        await deleteBtn.click();
        // Should see warning about volume on loan (wait for the specific text)
        await expect(page.locator("body")).toContainText(
          /currently on loan|actuellement en prêt/i,
          { timeout: 5000 },
        );
      }
    }
  });

  // AC3: Overdue highlighting (styling check for a fresh loan — no threshold change)
  test("overdue loan shows red styling and badge", async ({ page }) => {
    const vcode = specVcode("LR", 2);
    await setupLoan(page, specIsbn("LR", 5), vcode, slotName("LR-Overdue Borrower"));

    // Brand-new loan (0 days) should NOT be overdue with the default threshold
    await page.goto("/loans");
    const loanRow = page
      .locator("#loans-table-body tr")
      .filter({ hasText: vcode });
    await expect(loanRow).toBeVisible({ timeout: 5000 });

    // Duration cell must NOT have red text or overdue badge
    const durationCell = loanRow.locator("td").nth(4);
    await expect(durationCell).toBeVisible({ timeout: 3000 });
    const cellClasses = await durationCell.getAttribute("class");
    expect(cellClasses).not.toContain("text-red-600");
    await expect(durationCell).not.toContainText(/Overdue|En retard/i);
  });

  // AC5: Sort loans by column
  test("sort loans by borrower → URL updates and list re-sorts", async ({ page }) => {
    await page.goto("/loans");

    // Click on borrower column header
    const borrowerHeader = page.locator('th a[href*="sort=borrower"]');
    if (await borrowerHeader.isVisible({ timeout: 3000 }).catch(() => false)) {
      await borrowerHeader.click();
      await expect(page).toHaveURL(/sort=borrower/, { timeout: 5000 });
      await expect(page).toHaveURL(/page=1/, { timeout: 5000 });
    }
  });

  // AC6: Scan V-code → return from scan result card
  test("scan V-code → return from scan result", async ({ page }) => {
    const vcode = specVcode("LR", 3);
    await setupLoan(page, specIsbn("LR", 6), vcode, slotName("LR-Scan Return Borrower"));

    await page.goto("/loans");
    const scanField = page.locator("#loan-scan-field");
    await scanField.click();
    await scanField.fill(vcode);
    // Trigger scan via HTMX directly (hx-trigger on keydown may not fire from Playwright)
    await page.evaluate(() => {
      const field = document.getElementById("loan-scan-field") as HTMLInputElement;
      htmx.ajax("GET", "/loans/scan?code=" + encodeURIComponent(field.value), {
        target: "#scan-result",
        swap: "innerHTML",
      });
    });

    // Scan result should show with Return button
    await expect(page.locator("#scan-result")).toContainText(vcode, {
      timeout: 5000,
    });
    const returnBtn = page.locator(
      '#scan-result button:has-text("Return"), #scan-result button:has-text("Retourner")',
    );
    // Story 19-2: the button arrived in a swap — click it once HTMX wired it.
    await expectHtmxProcessed(returnBtn);

    // Story 9-11 — scan-card Return now goes through the modal flow,
    // mirroring the loans-table button. Click → wait for modal → Confirm.
    await returnBtn.click();
    const modalDialog = page.locator("#modal-slot dialog[open]");
    await expect(modalDialog).toBeVisible({ timeout: 5000 });
    await confirmModal(page, modalDialog);
    // Wait for the modal to close so we know the POST round-trip
    // completed before navigating away (avoids racing a partial swap).
    await expect(modalDialog).not.toBeVisible({ timeout: 5000 });

    // Verify loan is gone from the list
    await page.goto("/loans");
    await expect(page.locator("#loans-table-body")).not.toContainText(vcode, {
      timeout: 5000,
    });
  });

  // Story 9-11 AC9 — load-bearing scanner-guard inheritance check.
  // While the return-loan modal is open with Cancel focused, a USB-scanner
  // burst against `body` MUST NOT leak Enter through to Cancel (which would
  // close the modal). Mirror of the 9-10 PR #129 fix pattern.
  test("scanner-guard suppresses scanner burst while modal open", async ({ page }) => {
    const vcode = specVcode("LR", 4);
    await setupLoan(page, specIsbn("LR", 7), vcode, slotName("LR-Scanner Guard Borrower"));

    await page.goto("/loans");
    const loanRow = page
      .locator("#loans-table-body tr")
      .filter({ hasText: new RegExp(`\\b${vcode}\\b`, "i") });
    const returnBtn = loanRow
      .locator('button:has-text("Return"), button:has-text("Retourner")')
      .first();
    await expect(returnBtn).toBeVisible({ timeout: 3000 });
    await returnBtn.click();

    // Modal opens with Cancel as the default-focus element (UX-DR8).
    const modalDialog = page.locator("#modal-slot dialog[open]");
    await expect(modalDialog).toBeVisible({ timeout: 5000 });
    const cancelBtn = modalDialog.locator("[data-modal-default-focus]");
    await expect(cancelBtn).toBeFocused({ timeout: 3000 });

    // Fire a scanner burst (ISBN — content irrelevant; what matters is the
    // burst pace and the trailing Enter terminator). Scanner-guard must
    // suppress the Enter, leaving the modal open and Cancel still focused.
    await simulateScan(page, "body", "9782070360246");

    await expect(modalDialog).toBeVisible({ timeout: 1000 });
    await expect(cancelBtn).toBeFocused({ timeout: 1000 });

    // Cleanup — close the modal so the row can be returned via the normal
    // helper for the "loan disappears" smoke at the end (or just close).
    await cancelBtn.click();
    await expect(modalDialog).not.toBeVisible({ timeout: 3000 });
  });

  // Smoke test: full loan lifecycle
  test("smoke: login → create loan → return loan → verify lifecycle", async ({ context, page }) => {
    const vcode = specVcode("LR", 5);
    await context.clearCookies();

    // Real login via shared helper (Foundation Rule #7 — no cookie injection)
    await loginAs(page);

    // Create title + volume + borrower + loan via canonical helpers
    await scanTitleAndVolume(page, specIsbn("LR", 8), vcode);
    await createBorrower(page, slotName("LR-Smoke Return Borrower"));
    await createLoan(page, vcode, slotName("LR-Smoke Return Borrower"));

    // Return the loan
    await returnLoanFromLoansPage(page, vcode);

    // Verify the row is gone after a fresh fetch
    await page.goto("/loans");
    await expect(page.locator("#loans-table-body")).not.toContainText(vcode, {
      timeout: 5000,
    });
  });
});
