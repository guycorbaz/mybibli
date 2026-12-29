/**
 * Shared steps of the proposal journeys (epic 11): a `propose` key
 * created and revoked by an admin, a scanned title whose background
 * metadata fetch has settled, acceptance through the UX-DR8 modal.
 */
import { expect, Page, APIRequestContext, type Locator } from "@playwright/test";
import { loginAs } from "./auth";
import { specIsbn, type IsbnSpecId } from "./isbn";
import { titleIdFromSkeleton } from "./catalog";
import { createApiKey, revokeApiKey } from "./api-keys";
import { mcpCallTool } from "./mcp";
import { confirmModal } from "./modal";

export const ACCEPTED =
  /Proposal #\d+ accepted|Proposition n° \d+ acceptée|Vorschlag Nr\. \d+ angenommen|Proposta n\. \d+ accettata/i;

/** An admin creates a `propose` key (cookies cleared first). */
export async function newProposeKey(page: Page, prefix: string) {
  await page.context().clearCookies();
  await loginAs(page, "admin");
  return createApiKey(page, "propose", prefix);
}

/** An admin revokes the key (its pending proposals become outdated). */
export async function revokeProposeKey(page: Page, label: string) {
  await page.context().clearCookies();
  await loginAs(page, "admin");
  await page.goto("/admin?tab=api_keys");
  await revokeApiKey(page, label);
}

/** Scan `specIsbn(specId, seq)` and wait for its background metadata
 *  fetch (it bumps the title's version, which would make a proposal
 *  filed before it outdated). With `vcode`, a volume is added too.
 *  Returns the title id. */
export async function scanSettledTitle(
  page: Page,
  agent: APIRequestContext,
  key: string,
  specId: IsbnSpecId,
  seq: number,
  vcode?: string,
): Promise<number> {
  await page.goto("/catalog");
  const scanField = page.locator("#scan-field");
  await scanField.fill(specIsbn(specId, seq));
  await scanField.press("Enter");
  const titleId = Number(await titleIdFromSkeleton(page));
  expect(titleId).toBeGreaterThan(0);
  if (vcode) {
    await scanField.fill(vcode);
    await scanField.press("Enter");
    await expect(page.locator(".feedback-entry").filter({ hasText: vcode }).first()).toBeVisible({
      timeout: 10000,
    });
  }
  await expect
    .poll(
      async () =>
        (await mcpCallTool(agent, key, "get_title", { id: titleId })).structuredContent
          .publisher,
      { timeout: 15000 },
    )
    .toBe("Test Publisher");
  return titleId;
}

/** Accept the proposal open on the page through the modal. */
export async function acceptFromDetail(page: Page) {
  await page.locator("#proposal-accept-button").click();
  const dialog = page.locator("#modal-slot dialog");
  await expect(dialog).toBeVisible();
  await confirmModal(page, dialog);
  await expect(dialog).toBeHidden({ timeout: 10000 });
  await expect(page.locator("#proposal-detail-body")).toHaveAttribute(
    "data-proposal-status",
    "accepted",
  );
  await expect(
    page.locator("#feedback-list .feedback-entry").filter({ hasText: ACCEPTED }),
  ).toBeVisible({ timeout: 10000 });
}

/** The wide-screen navigation: the sidebar since story 14-1 (#547), the
 * desktop strip before (story 11-21). The default 1280 px viewport shows it. */
export const NAV = "nav#sidebar";
const PILL_LABEL = /Pending proposals|Propositions en attente|Offene Vorschläge|Proposte in attesa/;

/**
 * The pending count shown on the current page (story 11-21): the sidebar
 * entry's screen-reader count ("3 en attente", story 18-1 — part of the
 * accessible name "Propositions 3 en attente", no aria-label), 0 when it
 * carries none. Checks the badge text matches (capped at 99+) and, on
 * the home page, that the dashboard pill shows the same number. The
 * count is library-wide: callers assert relatively.
 */
export async function shownPendingCount(page: Page): Promise<number> {
  const entry = page.locator(`${NAV} a[href="/proposals"]`);
  await expect(entry).toHaveCount(1);
  const pending = entry.locator("[data-proposals-pending]");
  const badge = entry.locator("[data-proposals-badge]");
  const onHome = new URL(page.url()).pathname === "/";
  const pill = page.locator("#filter-tag-pending-proposals");
  if ((await pending.count()) === 0) {
    await expect(badge).toHaveCount(0);
    if (onHome) await expect(pill).toHaveCount(0);
    return 0;
  }
  const text = (await pending.textContent()) ?? "";
  expect(text).toMatch(/^\d+ (pending|en attente|ausstehend|in attesa)$/);
  const n = Number(/(\d+)/.exec(text)![1]);
  await expect(entry).not.toHaveAttribute("aria-label", /.*/);
  await expect(entry).toHaveAccessibleName(
    new RegExp(`^(Proposals|Propositions|Vorschläge|Proposte) ${n} `),
  );
  await expect(badge).toHaveText(n > 99 ? "99+" : String(n));
  await expect(badge).toHaveAttribute("aria-hidden", "true");
  if (onHome) {
    await expect(pill).toHaveAttribute("href", "/proposals");
    await expect(pill).toHaveAttribute("aria-label", new RegExp(`: ${n}$`));
    await expect(pill).toContainText(PILL_LABEL);
  }
  return n;
}

/**
 * Story 21-6 (#713 item 1) — the row of proposal `id` on the `/proposals`
 * list (`query`, pending by default), wherever it is. The list is
 * library-wide, newest first, 25 a page: a spec's own row leaves page 1 once
 * 25 proposals are filed after it by parallel specs. Follows the "next"
 * links until the row is there; the page stays on it. A row can move either
 * way while the walk runs (later when proposals are filed, earlier on a
 * pending list when a newer one is decided), so a walk that misses it starts
 * once more from page 1.
 */
export async function proposalListRow(
  page: Page,
  id: number,
  query = "status=pending",
): Promise<Locator> {
  const row = page.locator(`tr[data-proposal-id="${id}"]`);
  for (let walk = 0; walk < 2; walk++) {
    let href: string | null = `/proposals?${query}`;
    for (let pages = 0; href && pages < 40; pages++) {
      await page.goto(href);
      if ((await row.count()) > 0) return row;
      const next = page.locator('a[rel="next"]');
      href = (await next.count()) > 0 ? await next.first().getAttribute("href") : null;
    }
  }
  throw new Error(`proposal #${id} is on no page of /proposals?${query} (two walks)`);
}
