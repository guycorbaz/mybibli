import { test, expect, Page } from "@playwright/test";
import { loginAs } from "../../helpers/auth";
import { specIsbn } from "../../helpers/isbn";
import { createLocation, createChildLocation, freeLcodePair } from "../../helpers/locations";
import { checkAccessibility } from "../../helpers/accessibility";
import { specVcode, vcodeSlot } from "../../helpers/vcode";

/**
 * Story 21-3 (D5; #743, #732) — the series and location forms answer every
 * refusal on the form (Foundation Rule #3): a stale version re-renders the
 * stored values with the conflict above the form, and a second submit from
 * it saves; each location refusal (empty name, invalid type, a parent
 * creating a cycle, organisational with volumes — one, then two: story
 * 22-9, #781) sits under its field, the typed values kept and the heading
 * on the stored name.
 *
 * Data (Rule #23): spec id "FO"; names prefixed `FO-<slot>-<random>`; the
 * L-codes drawn free in `specLcode` bucket 9, 600–698 and 700–798, disjoint from
 * epic20-smoke's 800–998 (one range per test, `freeLcodePair`); two V-codes from the spec's block. The "someone else"
 * edit is made from a second page of the same browser.
 */

const SERIES_CONFLICT =
  /someone changed this series after you opened the form|quelqu’un a modifié cette série|Jemand hat diese Serie geändert|qualcuno ha modificato questa serie/;
const LOCATION_CONFLICT =
  /someone changed this location after you opened the form|quelqu’un a modifié cet emplacement|Jemand hat diesen Standort geändert|qualcuno ha modificato questa ubicazione/;
const REQUIRED = /This field is required|Ce champ est obligatoire|Dieses Feld ist erforderlich|Questo campo è obbligatorio/;
const INVALID_TYPE = /Invalid location type|Type d'emplacement invalide|Ungültiger Standorttyp|Tipo di ubicazione non valido/;
// Story 22-9 (#781, D13) — the approved copy: the cycle refusal says what
// to choose, the organisational refusal counts the volumes (`_one` / `_other`).
const CYCLE =
  /Choose a parent outside it|Choisissez un parent situé en dehors|Wählen Sie einen Ort außerhalb davon|Scegli un livello esterno/;
const ORGANIZATIONAL_ONE =
  /^This location cannot become organizational: 1 volume is shelved here\. Move it to another location first\.$|^Cet emplacement ne peut pas devenir organisationnel : 1 volume y est rangé\. Déplacez-le d’abord vers un autre emplacement\.$/;
const ORGANIZATIONAL_TWO =
  /^This location cannot become organizational: 2 volumes are shelved here\. Move them to another location first\.$|^Cet emplacement ne peut pas devenir organisationnel : 2 volumes y sont rangés\. Déplacez-les d’abord vers un autre emplacement\.$/;
const EDIT_LOCATION = /Edit location|Modifier l'emplacement|Standort bearbeiten|Modifica ubicazione/;

function prefix(): string {
  return `FO-${vcodeSlot()}-${Math.floor(Math.random() * 1e6)}`;
}

/** Create an open series through its form; returns its id. */
async function createSeries(page: Page, name: string): Promise<string> {
  await page.goto("/series/new");
  await page.locator("#series-name").fill(name);
  await page.locator("#series-form-submit").click();
  await expect(page).toHaveURL(/\/series\/\d+$/);
  return page.url().match(/\/series\/(\d+)$/)![1] as string;
}

/** The id of the location carrying `code` (through `/scan?code=`). */
async function locationId(page: Page, code: string): Promise<string> {
  await page.goto(`/scan?code=${code}`);
  await expect(page).toHaveURL(/\/location\/\d+$/);
  return page.url().match(/\/location\/(\d+)$/)![1] as string;
}

/**
 * Scan a title of the spec (`isbnSeq`: one title per volume, so the
 * CR #300 "another copy" confirmation never opens), a new volume `vcode`
 * on it, then the location `lcode` (named `name`): the volume is shelved
 * there.
 */
async function shelveNewVolume(
  page: Page,
  isbnSeq: number,
  vcode: string,
  lcode: string,
  name: string,
): Promise<void> {
  await page.goto("/catalog");
  const scanField = page.locator("#scan-field");
  await scanField.fill(specIsbn("FO", isbnSeq + vcodeSlot()));
  await scanField.press("Enter");
  await expect(page.locator(".feedback-skeleton, .feedback-entry").first()).toBeVisible({
    timeout: 10000,
  });
  await scanField.fill(vcode);
  await scanField.press("Enter");
  await expect(page.locator(".feedback-entry").filter({ hasText: vcode }).first()).toBeVisible({
    timeout: 10000,
  });
  await scanField.fill(lcode);
  await scanField.press("Enter");
  await expect(
    page.locator(".feedback-entry").filter({ hasText: vcode }).filter({ hasText: name }).first(),
  ).toBeVisible({ timeout: 10000 });
}

/** The field `id` carries its message `#<id>-error`, matching `text`. */
async function expectRefusedField(page: Page, id: string, text: RegExp): Promise<void> {
  const error = page.locator(`#${id}-error`);
  await expect(error).toBeVisible();
  await expect(error).toHaveText(text);
  const field = page.locator(`#${id}`);
  await expect(field).toHaveAttribute("aria-invalid", "true");
  await expect(field).toHaveAttribute("aria-describedby", `${id}-error`);
}

test.describe("Series and location forms answer on the form (story 21-3)", () => {
  test.beforeEach(async ({ page }) => {
    await loginAs(page);
  });

  test("series: a stale version shows the stored values above the form, then saves", async ({
    page,
    context,
  }) => {
    const name = `${prefix()}-Series`;
    const id = await createSeries(page, name);

    // A field refusal still sits under its field (story 20-3).
    await page.goto(`/series/${id}/edit`);
    await page.locator("#series-type").selectOption("closed");
    await page.locator("#series-total").fill("");
    await page.locator("#series-form-submit").click();
    await expectRefusedField(
      page,
      "series-total",
      /Total volume count is required|nombre total de volumes est obligatoire|Gesamtzahl ist für abgeschlossene|numero totale di esemplari/,
    );
    await expect(page.locator("#series-form-error")).toHaveCount(0);

    // The form is opened, then someone else saves the series.
    await page.goto(`/series/${id}/edit`);
    await expect(page.locator("#series-name")).toHaveValue(name);
    const other = await context.newPage();
    await other.goto(`/series/${id}/edit`);
    await other.locator("#series-name").fill(`${name} (theirs)`);
    await other.locator("#series-form-submit").click();
    await expect(other).toHaveURL(new RegExp(`/series/${id}$`));
    await other.close();

    // Our submit is refused with the conflict above the form.
    await page.locator("#series-name").fill(`${name} (mine)`);
    await page.locator("#series-form-submit").click();
    const alert = page.locator("#series-form-error");
    await expect(alert).toBeVisible();
    await expect(alert).toHaveAttribute("role", "alert");
    await expect(alert).toHaveText(SERIES_CONFLICT);
    await expect(page.locator("#series-name")).toHaveValue(`${name} (theirs)`);
    await expect(page.locator("#series-name")).not.toHaveAttribute("aria-invalid", "true");
    await checkAccessibility(page);

    // A second submit from that form saves.
    await page.locator("#series-name").fill(`${name} (mine)`);
    await page.locator("#series-form-submit").click();
    await expect(page).toHaveURL(new RegExp(`/series/${id}$`));
    await expect(page.locator("h1")).toContainText(`${name} (mine)`);
  });

  test("location: each refusal sits under its field, the typed values kept", async ({ page }) => {
    const p = prefix();
    const room = `${p}-Room`;
    const shelf = `${p}-Shelf`;
    const [roomCode, shelfCode] = await freeLcodePair(page, 9, 600, 698);
    await createLocation(page, room, roomCode);
    await createChildLocation(page, room, shelf, shelfCode);
    const shelfId = await locationId(page, shelfCode);

    // A volume shelved in the room, for the organisational refusal.
    await shelveNewVolume(page, 100, specVcode("FO", 0), roomCode, room);

    const roomId = await locationId(page, roomCode);
    const edit = `/locations/${roomId}/edit`;
    const heading = page.locator("h1");

    // Empty name (spaces pass the browser's `required`).
    await page.goto(edit);
    await page.locator("#edit-name").fill("   ");
    await page.locator("#edit-location-submit").click();
    await expectRefusedField(page, "edit-name", REQUIRED);
    await expect(heading).toHaveText(new RegExp(`(?:${EDIT_LOCATION.source}): ${room}$`));
    await expect(page).toHaveTitle(new RegExp(`: ${room} — mybibli$`));
    await checkAccessibility(page);

    // An invalid type (a type deleted meanwhile, played by an extra option).
    await page.goto(edit);
    await page.locator("#edit-name").fill(`${room} typed`);
    await page.locator("#edit-type").evaluate((select) => {
      const option = document.createElement("option");
      option.value = "FO-no-such-type";
      option.textContent = "FO-no-such-type";
      select.appendChild(option);
    });
    await page.locator("#edit-type").selectOption("FO-no-such-type");
    await page.locator("#edit-location-submit").click();
    await expectRefusedField(page, "edit-type", INVALID_TYPE);
    await expect(page.locator("#edit-name")).toHaveValue(`${room} typed`);
    await expect(heading).toHaveText(new RegExp(`: ${room}$`));

    // Its own child as parent: a cycle.
    await page.goto(edit);
    await page.locator("#edit-name").fill(`${room} typed`);
    await page.locator("#edit-parent").selectOption(shelfId);
    await page.locator("#edit-location-submit").click();
    await expectRefusedField(page, "edit-parent", CYCLE);
    await expect(page.locator("#edit-parent")).toHaveValue(shelfId);
    await expect(page.locator("#edit-name")).toHaveValue(`${room} typed`);
    await expect(heading).toHaveText(new RegExp(`: ${room}$`));

    // Organisational while a volume is shelved here.
    await page.goto(edit);
    await page.locator("#edit-organizational").check();
    await page.locator("#edit-location-submit").click();
    await expectRefusedField(page, "edit-organizational", ORGANIZATIONAL_ONE);
    await expect(page.locator("#edit-organizational")).toBeChecked();
    await expect(heading).toHaveText(new RegExp(`: ${room}$`));

    // Story 22-9 (#781) — with a second volume here, the message counts
    // both (the `_other` line).
    await shelveNewVolume(page, 300, specVcode("FO", 1), roomCode, room);
    await page.goto(edit);
    await page.locator("#edit-organizational").check();
    await page.locator("#edit-location-submit").click();
    await expectRefusedField(page, "edit-organizational", ORGANIZATIONAL_TWO);
    await expect(page.locator("#edit-organizational")).toBeChecked();

    // Nothing was written.
    await page.goto(edit);
    await expect(page.locator("#edit-name")).toHaveValue(room);
    await expect(page.locator("#edit-parent")).toHaveValue("");
    await expect(page.locator("#edit-organizational")).not.toBeChecked();
  });

  test("location: a stale version shows the stored values above the form, then saves", async ({
    page,
    context,
  }) => {
    const p = prefix();
    const name = `${p}-Attic`;
    const [code] = await freeLcodePair(page, 9, 700, 798);
    await createLocation(page, name, code);
    const id = await locationId(page, code);

    await page.goto(`/locations/${id}/edit`);
    const other = await context.newPage();
    await other.goto(`/locations/${id}/edit`);
    await other.locator("#edit-name").fill(`${name} theirs`);
    await other.locator("#edit-location-submit").click();
    await expect(other).toHaveURL(/\/locations\/?$/);
    await other.close();

    await page.locator("#edit-name").fill(`${name} mine`);
    await page.locator("#edit-location-submit").click();
    const alert = page.locator("#edit-location-error");
    await expect(alert).toBeVisible();
    await expect(alert).toHaveAttribute("role", "alert");
    await expect(alert).toHaveText(LOCATION_CONFLICT);
    await expect(page.locator("#edit-name")).toHaveValue(`${name} theirs`);
    await expect(page.locator("h1")).toHaveText(new RegExp(`: ${name} theirs$`));
    await checkAccessibility(page);

    await page.locator("#edit-name").fill(`${name} mine`);
    await page.locator("#edit-location-submit").click();
    await expect(page).toHaveURL(/\/locations\/?$/);
    await page.goto(`/location/${id}`);
    await expect(page.locator("h1")).toHaveText(`${name} mine`);
  });
});
