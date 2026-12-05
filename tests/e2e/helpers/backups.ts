import { expect, type Page } from "@playwright/test";

/**
 * Story 19-7 (#657, D9) — press "Back up now" on Admin → Backups and return
 * the text of the answer.
 *
 * Since story 19-7 the backup scheduler can hold the one-backup-at-a-time
 * guard for a few seconds (a scheduled check, a rotation), and the answer is
 * then "a backup is already being written" — a real user scenario, not a
 * flake. The press is then retried exactly once, 5 s later (the guard is
 * held for seconds); a second "already running" fails the step. Any other
 * answer is returned as it is. The page must be on the Backups tab.
 */
const ALREADY_RUNNING =
  /already being written|déjà en cours d.écriture|bereits eine Sicherung geschrieben|già in corso la scrittura/i;

/**
 * Stories 21-2 / 21-10 — save the automatic-backup interval (`hours`, a
 * value of `#backup-interval`) from Admin → System; returns the previous
 * one. A scheduled check holds the backup guard while it writes, and a
 * permanent delete then leaves the cover file for the cover check (21-2,
 * D2): a spec asserting the file is gone turns the schedule off ("0") for
 * its run, alone in its project, and puts the saved value back.
 */
export async function setBackupInterval(page: Page, hours: string): Promise<string> {
  await page.goto("/admin?tab=system", { waitUntil: "domcontentloaded" });
  const select = page.locator("#backup-interval");
  const before = await select.inputValue();
  await select.selectOption(hours);
  const saved = page.waitForResponse(
    (r) => new URL(r.url()).pathname === "/admin/system/backups" && r.request().method() === "POST",
  );
  await page.locator("#admin-system-backups-submit").click();
  expect((await saved).status()).toBe(200);
  return before;
}

/** One press; the body of the server's answer. */
async function press(page: Page): Promise<string> {
  const response = page.waitForResponse(
    (r) => new URL(r.url()).pathname === "/admin/backups" && r.request().method() === "POST",
    { timeout: 60000 },
  );
  await page.locator("#admin-backups-run").click();
  return (await response).text();
}

export async function backUpNow(page: Page): Promise<string> {
  let presses = 0;
  let body = "";
  // `toPass` only spaces the attempts (5 s); the counter bounds them to two
  // presses: a third attempt returns without pressing, and the check below
  // fails on a second "already running".
  await expect(async () => {
    if (presses === 2) return;
    presses += 1;
    body = await press(page);
    expect(body, "the guard was free").not.toMatch(ALREADY_RUNNING);
  }).toPass({ intervals: [5000], timeout: 150000 });
  expect(body, "still running after one retry").not.toMatch(ALREADY_RUNNING);
  const answer = page.locator("#admin-backups-feedback .feedback-entry");
  await expect(answer).toHaveCount(1, { timeout: 10000 });
  await expect(answer).not.toContainText(ALREADY_RUNNING);
  return (await answer.textContent()) ?? "";
}

/**
 * Story 19-8 copy, shared by the restore spec and the epic 19 smoke (19-10):
 * a backup file name, the row's "Restore…" button, the modal title, the
 * "this instance" origin and the end of the success line (EN | FR | DE | IT).
 */
export const FILE_NAME = /mybibli-[0-9a-f]{16}-\d{8}T\d{6}Z\.tar\.gz/;
export const RESTORE_BUTTON =
  /Restore the backup of|Restaurer la sauvegarde du|Die Sicherung vom .* wiederherstellen|Ripristina il backup del/i;
export const MODAL_TITLE =
  /Restore this backup\?|Restaurer cette sauvegarde \?|Diese Sicherung wiederherstellen\?|Ripristinare questo backup\?/i;
export const THIS_INSTANCE = /This instance|Cette instance|Diese Instanz|Questa istanza/i;
export const EVERYONE_LOGGED_OUT =
  /Everyone has been logged out|Tout le monde a été déconnecté|Alle wurden abgemeldet|Tutti sono stati disconnessi/i;
