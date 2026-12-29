import { test } from "@playwright/test";

/**
 * Per-spec unique ISBN-13 generator for E2E test data isolation.
 *
 * Each spec file uses a unique 2-character specId to generate ISBNs that
 * never collide with other specs, enabling fullyParallel: true execution.
 *
 * The generated ISBNs have valid EAN-13 check digits and are recognized
 * by the mock metadata server's catch-all handler (returns synthetic metadata
 * for any ISBN not in the known dictionaries).
 */

/**
 * The spec ids of `specIsbn`, each with the spec file(s) that own it (#807),
 * by file name without `.spec.ts`. A new spec adds its line here:
 *
 * - `IsbnSpecId` is the union of the keys: an undeclared id fails
 *   `tsc --noEmit`, and so does a key written twice;
 * - `specIsbn` throws when a spec file uses an id it does not own, so two
 *   specs cannot scan the same ISBNs without saying so here;
 * - two ids giving the same ISBN prefix throw when this module loads.
 */
export const ISBN_SPECS = {
  AX: ["accessibility-full"],
  BF: ["bulk-cover-refetch"],
  BL: ["borrower-loans"],
  BN: ["cover-fallbacks"],
  BT: ["browse-toggle"],
  CB: ["cover-upload-limits"],
  CC: ["catalog-contributor"],
  CI: ["cover-image"],
  CK: ["csrf"],
  CL: ["classification-fieldset"],
  CM: ["catalog-metadata"],
  CS: ["csp-headers"],
  CT: ["catalog-title"],
  CU: ["contributor-live-name"],
  CV: ["catalog-volume"],
  CZ: ["contributor-merge"],
  DA: ["date-added"],
  DC: ["dewey-code"],
  DG: ["admin-default-genre"],
  DL: ["scan-duplicates-existing-label"],
  E0: ["epic20-smoke"],
  E1: ["epic22-smoke"],
  E2: ["epic21-smoke"],
  E3: ["epic13-smoke"],
  E4: ["epic14-smoke"],
  E5: ["epic15-smoke"],
  E7: ["epic17-smoke"],
  E8: ["epic18-smoke"],
  E9: ["epic19-smoke"],
  EK: ["series-epic11-smoke"],
  EL: ["entity-labels"],
  EM: ["epic23-smoke"],
  ES: ["epic2-smoke"],
  EZ: ["proposals-epic12-smoke"],
  FO: ["forms-on-form"],
  FP: ["location-full-path"],
  FR: ["form-refusals"],
  HC: ["highest-label-codes"],
  HD: ["html-description"],
  HL: ["admin-health-label-watermarks"],
  HS: ["home-search"],
  IH: ["catalog-isbn-separators"],
  IR: ["isbn-one-rule"],
  IV: ["cover-fallbacks"],
  IX: ["catalog-isbn10"],
  KC: ["admin-cover-check"],
  LB: ["mcp-label-proposal"],
  LN: ["loans"],
  LP: ["labels-page"],
  LR: ["loan-returns"],
  LS: ["login-smoke"],
  MA: ["metadata-cover-proposal-accept"],
  MC: ["mobile-datatable-cards"],
  MD: ["mcp-metadata-proposal"],
  ME: ["metadata-editing"],
  MG: ["mcp-gaps-tools"],
  MP: ["mcp-endpoint"],
  MR: ["mcp-read-tools"],
  MT: ["media-type-scanning"],
  MV: ["volume-move"],
  NB: ["proposals-access"],
  NH: ["navbar-hamburger"],
  OV: ["home"],
  PC: ["mcp-cover-proposal"],
  PE: ["series-proposal-edit"],
  PG: ["purge-removes-cover"],
  PW: ["phone-comfort"],
  PH: ["mcp-proposal-history"],
  PR: ["proposals-review"],
  PV: ["catalog-phantom-volume-confirm"],
  RL: ["reader-language"],
  RS: ["admin-backup-restore"],
  RT: ["series-selector-recent-table"],
  SA: ["series-proposal-accept"],
  SB: ["proposal-side-by-side"],
  SD: ["sidebar"],
  SE: ["series"],
  SF: ["scan-and-forms-lows"],
  SG: ["scanner-guard"],
  SH: ["shelving"],
  SJ: ["series-combobox"],
  SK: ["session-dead-cookie"],
  SN: ["series-create-from-title"],
  SQ: ["mcp-series-proposals"],
  ST: ["series-total-tomes"],
  TC: ["location-tree-count"],
  TI: ["title-id-search"],
  TM: ["title-merge"],
  // epic13-smoke scans the marker ISBN of the 13-10 mock case, in a band
  // of `seq` that tome-number never draws.
  TN: ["tome-number", "epic13-smoke"],
  TP: ["title-volume-add"],
  TZ: ["instance-time-zone"],
  UC: ["title-cover-upload-cta"],
  UH: ["home"],
  VA: ["volume-page-amounts"],
  VC: ["value-coverage"],
  VL: ["title-detail-volumes"],
  VR: ["vcode-label-recovery"],
  VV: ["volume-value-proposal"],
  WC: ["camera-scan"],
  XC: ["cross-cutting"],
  XT: ["series-expected-tomes"],
} as const satisfies Record<string, readonly string[]>;

export type IsbnSpecId = keyof typeof ISBN_SPECS;

/** The four digits a spec id gives its ISBNs. */
function idDigits(specId: string): string {
  if (specId.length !== 2) {
    throw new Error(`specId must be exactly 2 characters, got "${specId}"`);
  }
  return [0, 1]
    .map((i) => (specId.charCodeAt(i) % 100).toString().padStart(2, "0"))
    .join("");
}

/** Load-time check of the registry; exported for a direct call. */
export function checkIsbnSpecs(
  specs: Readonly<Record<string, readonly string[]>> = ISBN_SPECS,
): void {
  const owners = new Map<string, string>();
  for (const id of Object.keys(specs)) {
    const digits = idDigits(id);
    const owner = owners.get(digits);
    if (owner !== undefined) {
      throw new Error(`ISBN_SPECS: "${owner}" and "${id}" give the same ISBNs`);
    }
    owners.set(digits, id);
  }
}

checkIsbnSpecs();

/**
 * The spec file (without `.spec.ts`) asking for an ISBN: the running test's,
 * else the one on the call stack (a constant computed while the file loads).
 * `null` outside any spec (`playwright.config.ts`).
 */
function callingSpec(): string | null {
  let where = "";
  try {
    where = test.info().file;
  } catch {
    where = new Error().stack ?? "";
  }
  return where.match(/([\w-]+)\.spec\.ts/)?.[1] ?? null;
}

/** Throws when `spec` (a file name without `.spec.ts`) does not own `specId`. */
export function assertIsbnOwner(specId: IsbnSpecId, spec: string | null): void {
  const owners: readonly string[] | undefined = ISBN_SPECS[specId];
  if (owners === undefined) {
    throw new Error(`ISBN spec id "${specId}" is not declared in ISBN_SPECS`);
  }
  if (spec !== null && !owners.includes(spec)) {
    throw new Error(
      `ISBN spec id "${specId}" belongs to ${owners.join(", ")}, not to ${spec}: ` +
        `declare an id of its own in ISBN_SPECS (helpers/isbn.ts)`,
    );
  }
}

/**
 * Generate a valid ISBN-13 from a spec identifier and sequence number.
 *
 * Format: 978 + char1code(2d) + char2code(2d) + seq(5d) + checkdigit(1d) = 13 digits
 *
 * @param specId - the spec's 2-character id, a key of `ISBN_SPECS` (e.g., "CT" for catalog-title)
 * @param seq - Sequence number within the spec (default 1), 0-99999
 * @returns Valid 13-digit ISBN string starting with 978
 */
export function specIsbn(specId: IsbnSpecId, seq: number = 1): string {
  assertIsbnOwner(specId, callingSpec());
  const seqStr = seq.toString().padStart(5, "0");

  const prefix = `978${idDigits(specId)}${seqStr}`;
  // prefix is 12 digits: 978 + 2 + 2 + 5 = 12

  const checkDigit = computeEan13CheckDigit(prefix);
  return `${prefix}${checkDigit}`;
}

/**
 * ISBN-10 form of `specIsbn(specId, seq)` (story 11-1, #497).
 *
 * Every `specIsbn` value starts with 978, so it has an ISBN-10: drop the
 * `978` prefix and the EAN-13 check digit, then append the ISBN-10
 * modulo-11 check digit (weights 10..2, `X` stands for 10). The server
 * must convert this value back to exactly `specIsbn(specId, seq)`.
 *
 * @returns `{ isbn10, isbn13 }` — the pair a spec scans and asserts on
 */
export function specIsbn10(
  specId: IsbnSpecId,
  seq: number = 1,
): { isbn10: string; isbn13: string } {
  const isbn13 = specIsbn(specId, seq);
  const body = isbn13.slice(3, 12);
  let sum = 0;
  for (let i = 0; i < 9; i++) {
    sum += parseInt(body[i]!, 10) * (10 - i);
  }
  const check = (11 - (sum % 11)) % 11;
  return { isbn10: body + (check === 10 ? "X" : check.toString()), isbn13 };
}

/**
 * Per-spec unique location code (L-code) generator (#22).
 *
 * L-codes are validated as exactly `"L"` + 4 ASCII digits
 * (`LocationService::validate_lcode`), so the addressable space is only 4
 * digits. This helper formalizes the convention the specs already follow by
 * hand: the leading digit is a per-spec bucket (1-9) and the trailing 3 digits
 * are a sequence (0-999), e.g. `specLcode(4, 1) === "L4001"`. Pass a bucket
 * that is unique to your spec file to keep labels collision-free under
 * `fullyParallel: true`.
 *
 * @param bucket - Per-spec bucket digit, 1-9
 * @param seq - Sequence within the spec, 0-999 (default 1)
 * @returns A valid 5-character L-code
 */
export function specLcode(bucket: number, seq: number = 1): string {
  if (!Number.isInteger(bucket) || bucket < 1 || bucket > 9) {
    throw new Error(`L-code bucket must be an integer 1-9, got ${bucket}`);
  }
  if (!Number.isInteger(seq) || seq < 0 || seq > 999) {
    throw new Error(`L-code seq must be an integer 0-999, got ${seq}`);
  }
  return `L${bucket}${seq.toString().padStart(3, "0")}`;
}

/**
 * Compute EAN-13 check digit (modulo 10 algorithm).
 * @param first12 - First 12 digits of the ISBN
 * @returns Single check digit character (0-9)
 */
function computeEan13CheckDigit(first12: string): string {
  let sum = 0;
  for (let i = 0; i < 12; i++) {
    const digit = parseInt(first12[i]!, 10);
    sum += i % 2 === 0 ? digit : digit * 3;
  }
  const remainder = sum % 10;
  return (remainder === 0 ? 0 : 10 - remainder).toString();
}
