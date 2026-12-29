/**
 * #807 — the registry of ISBN spec ids (`helpers/isbn.ts`) refuses an id
 * borrowed from another spec, and two ids that give the same ISBNs. No page,
 * no data.
 */
import { test, expect } from "@playwright/test";
import { checkIsbnSpecs, specIsbn } from "../../helpers/isbn";

test.describe("ISBN spec ids (#807)", () => {
  test("an id owned by another spec is refused", () => {
    expect(() => specIsbn("SB", 1)).toThrow(/belongs to proposal-side-by-side, not to isbn-registry/);
  });

  test("two ids with the same digits are refused", () => {
    expect(() => checkIsbnSpecs({ AA: ["one"], AB: ["two"] })).not.toThrow();
    // "0" and U+0094 are 100 apart: the same two digits.
    expect(() => checkIsbnSpecs({ "0A": ["one"], "\u0094A": ["two"] })).toThrow(/same ISBNs/);
  });
});
