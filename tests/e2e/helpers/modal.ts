import { type Locator, type Page } from "@playwright/test";
import { expectHtmxProcessed } from "./htmx";

/** The open UX-DR8 modal of the page (Pattern A, `static/js/modal.js`). */
export const MODAL_DIALOG = "#modal-slot dialog[open]";

/**
 * Story 21-6 (#723) — click the Confirm button of a UX-DR8 modal, once HTMX
 * has wired it.
 *
 * The modal is swapped into `#modal-slot` by HTMX, which wires its form
 * (`hx-delete` / `hx-post`, no `method` / `action`) in a settle task ~20 ms
 * after the swap. A Confirm clicked in that window is a native GET submit:
 * the page reloads and nothing is done (#685, the watermark flake of 19-3).
 *
 * `scope` is the dialog to confirm when it is not the page's
 * `#modal-slot dialog[open]` — e.g. `#admin-modal-slot dialog[open]`
 * (Pattern B), or a dialog in another page of the test. This is the only
 * place a spec clicks `[data-modal-confirm]` (`modal-confirm-clicks.sh`).
 */
export async function confirmModal(page: Page, scope?: Locator): Promise<void> {
  const dialog = scope ?? page.locator(MODAL_DIALOG);
  const confirm = dialog.locator("[data-modal-confirm]");
  await expectHtmxProcessed(confirm);
  await confirm.click();
}

/** The open Pattern B modal of Admin → Reference data / API keys
 *  (`static/js/inline-form.js`). */
export const ADMIN_MODAL_DIALOG = "#admin-modal-slot dialog[open]";

/**
 * Story 21-6 (#723) — click the submit button of the open Pattern B modal
 * (`#admin-modal-slot`: reference-data delete, API-key revoke…), once HTMX
 * has wired its form. Those forms carry `method="POST"` + `action`: a click
 * before the wiring is a native POST that leaves the page for a bare
 * fragment. They have one submit button and no `[data-modal-confirm]`.
 */
export async function confirmAdminModal(page: Page): Promise<void> {
  const submit = page.locator(`${ADMIN_MODAL_DIALOG} form button[type="submit"]`);
  await expectHtmxProcessed(submit);
  await submit.click();
}
