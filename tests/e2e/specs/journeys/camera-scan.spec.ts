import { test, expect, Page } from "@playwright/test";
import { loginAs } from "../../helpers/auth";
import { specIsbn } from "../../helpers/isbn";
import { specVcode } from "../../helpers/vcode";
import { code128Modules, ean13Modules, upcAModules } from "../../helpers/barcode";
import { simulateScan } from "../../helpers/scanner";
import { titleIdFromSkeleton } from "../../helpers/catalog";
import { checkAccessibility } from "../../helpers/accessibility";

// Camera scan — runs in the `camera` project (playwright.config.ts), whose
// fake camera shows the EAN-13 of specIsbn("WC", 1), permission granted.
const CAMERA_ISBN = specIsbn("WC", 1);
const TITLE_PAGE_ISBN = specIsbn("WC", 2);

// A UPC-A (CDs, films) with a valid check digit. A USB scanner sends its 12
// digits; the same symbol read as an EAN-13 is these digits after a 0.
const UPC_A = "036000291452";

const CAMERA_BUTTON = /^(Camera|Caméra|Kamera|Fotocamera)$/;
const DIALOG = "#camera-scan-dialog";

/** Draw `modules` as a barcode on a canvas in the page and decode it there. */
async function decodeDrawn(page: Page, modules: string): Promise<string | null> {
  return page.evaluate(async (mods) => {
    const px = 3;
    const quiet = 20 * px;
    const canvas = document.createElement("canvas");
    canvas.width = mods.length * px + 2 * quiet;
    canvas.height = 160;
    const ctx = canvas.getContext("2d")!;
    ctx.fillStyle = "#fff";
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.fillStyle = "#000";
    for (let i = 0; i < mods.length; i++) {
      if (mods[i] === "1") ctx.fillRect(quiet + i * px, 20, px, 120);
    }
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    return (window as any).mybibliCameraScan.decode(canvas);
  }, modules);
}

test.describe("Camera scan", () => {
  test.beforeEach(async ({ page }) => {
    await loginAs(page, "librarian");
  });

  test("the camera reads an ISBN on /catalog: posted as a scan, focus back on the Camera button", async ({
    page,
  }) => {
    await page.goto("/catalog");
    const button = page.getByRole("button", { name: CAMERA_BUTTON });
    await expect(button).toBeVisible();
    // The scan field keeps its autofocus once the button sits beside it.
    await expect(page.locator("#scan-field")).toBeFocused();

    const scans = page.waitForRequest(
      (r) => r.url().endsWith("/catalog/scan") && r.method() === "POST",
    );
    await button.click();

    // The first read closes the dialog and posts the code like a scan.
    const request = await scans;
    expect(request.postData() ?? "").toContain(`code=${CAMERA_ISBN}`);
    await expect(page.locator(DIALOG)).not.toBeVisible();
    await expect(
      page.locator("#feedback-list .feedback-skeleton, #feedback-list .feedback-entry").first(),
    ).toBeVisible({ timeout: 10000 });
    await expect(page.locator("#context-banner")).not.toHaveClass(/hidden/);
    // Rule #21 — focus returns to what held it: the Camera button.
    await expect(button).toBeFocused();
  });

  test("a Code-128 V-code label and an EAN-13 drawn in the page decode to their codes", async ({
    page,
  }) => {
    await page.goto("/catalog");
    const vcode = specVcode("WC", 0);
    expect(await decodeDrawn(page, code128Modules(vcode))).toBe(vcode);
    const isbn = specIsbn("WC", 3);
    expect(await decodeDrawn(page, ean13Modules(isbn))).toBe(isbn);
  });

  test("ZXing reads a UPC-A as its 12 digits, as a USB scanner sends it", async ({ page }) => {
    await page.goto("/catalog");
    // Chromium on Linux has no BarcodeDetector: this is the ZXing fallback.
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    expect(await page.evaluate(() => (window as any).mybibliCameraScan.decoderName())).toBe("zxing");
    expect(await decodeDrawn(page, upcAModules(UPC_A))).toBe(UPC_A);
  });

  test("BarcodeDetector's UPC-A gives the same 12 digits, whether it reports EAN-13 or UPC-A", async ({
    page,
  }) => {
    // A stand-in BarcodeDetector answering each detect() with the next read:
    // the same disc as some platforms report it (EAN-13 with a leading 0) and
    // as others do (UPC-A), then an ISBN, which must stay as read.
    await page.addInitScript((upc) => {
      const reads = [
        { format: "ean_13", rawValue: `0${upc}` },
        { format: "upc_a", rawValue: upc },
        { format: "ean_13", rawValue: "9782070360246" },
      ];
      class FakeDetector {
        static getSupportedFormats() {
          return Promise.resolve(["ean_13", "ean_8", "upc_a", "upc_e", "code_128"]);
        }
        detect() {
          return Promise.resolve([reads.shift()]);
        }
      }
      // eslint-disable-next-line @typescript-eslint/no-explicit-any
      (window as any).BarcodeDetector = FakeDetector;
    }, UPC_A);
    await page.goto("/catalog");
    const results = await page.evaluate(async () => {
      // eslint-disable-next-line @typescript-eslint/no-explicit-any
      const scan = (window as any).mybibliCameraScan;
      const canvas = document.createElement("canvas");
      return {
        name: await scan.decoderName(),
        reads: [await scan.decode(canvas), await scan.decode(canvas), await scan.decode(canvas)],
      };
    });
    expect(results.name).toBe("native");
    expect(results.reads).toEqual([UPC_A, UPC_A, "9782070360246"]);
  });

  test("a refused camera says why in the dialog; Escape closes it and gives focus back", async ({
    page,
  }) => {
    await page.addInitScript(() => {
      navigator.mediaDevices.getUserMedia = () =>
        Promise.reject(new DOMException("denied", "NotAllowedError"));
    });
    await page.goto("/catalog");
    const button = page.getByRole("button", { name: CAMERA_BUTTON });
    await button.click();

    const dialog = page.getByRole("dialog", { name: /Scan with the camera|Scanner avec la caméra/ });
    await expect(dialog).toBeVisible();
    await expect(page.locator("#camera-scan-status")).toHaveAttribute(
      "data-camera-scan-state",
      "error_denied",
    );
    await expect(page.locator("#camera-scan-status")).toContainText(
      /Allow the camera|Autorisez la caméra/,
    );
    await checkAccessibility(page);

    // One Escape closes the dialog, and only the dialog: the page's own
    // Escape handler (it empties the title form) never sees it.
    const titleForm = page.locator("#title-form-container");
    const titleFormBefore = await titleForm.innerHTML();
    await page.keyboard.press("Escape");
    await expect(dialog).not.toBeVisible();
    await expect(button).toBeFocused();
    expect(await titleForm.innerHTML()).toBe(titleFormBefore);
  });

  test("no Camera button where the browser cannot open a camera; the scan field still works", async ({
    page,
  }) => {
    await page.addInitScript(() => {
      Object.defineProperty(Navigator.prototype, "mediaDevices", {
        configurable: true,
        get: () => undefined,
      });
    });
    await page.goto("/catalog");
    await expect(page.locator("#scan-field")).toBeFocused();
    await expect(page.getByRole("button", { name: CAMERA_BUTTON })).toHaveCount(0);
    await expect(page.locator("[data-camera-scan-wired]")).toHaveCount(0);

    // A USB scanner burst is posted as before.
    const isbn = specIsbn("WC", 4);
    const scan = page.waitForRequest(
      (r) => r.url().endsWith("/catalog/scan") && r.method() === "POST",
    );
    await simulateScan(page, "#scan-field", isbn);
    expect((await scan).postData() ?? "").toContain(`code=${isbn}`);
  });

  test("the title page's V-code field has its Camera button too", async ({ page }) => {
    await page.goto("/catalog");
    await simulateScan(page, "#scan-field", TITLE_PAGE_ISBN);
    const id = await titleIdFromSkeleton(page);
    await page.goto(`/title/${id}`);
    const field = page.locator("#title-volume-vcode");
    await expect(field).toBeVisible();
    await expect(
      page.locator('button[data-camera-scan-for="title-volume-vcode"]'),
    ).toHaveText(CAMERA_BUTTON);
    await checkAccessibility(page);
  });
});
