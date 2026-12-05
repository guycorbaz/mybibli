#!/usr/bin/env bash
# Story 21-6 — self-test of the E2E grep gates (english-literals.sh,
# modal-confirm-clicks.sh, vcode-literals.sh; gate-lib.pl through the first two).
#
# Each case plants files in a throwaway tree shaped like tests/e2e (specs/,
# helpers/) and checks the gate's verdict: a planted offence must be refused
# (exit 1, the offending file named), a compliant file accepted (exit 0).
# A gate that silently stops matching fails here, not in review.
#
# Usage: tests/e2e/gates-selftest.sh   (exit 1 on the first wrong verdict)
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

fails=0
n=0

# case <gate> <expect: pass|refuse> <description> <path>=<content>...
case_() {
  local gate=$1 expect=$2 what=$3
  shift 3
  local root="$work/case$((n += 1))"
  mkdir -p "$root/specs/journeys" "$root/helpers"
  local planted=""
  for spec in "$@"; do
    local path=${spec%%=*}
    mkdir -p "$root/$(dirname "$path")"
    printf '%s\n' "${spec#*=}" >"$root/$path"
    planted=$path
  done
  local out status=0
  out=$("$here/$gate" "$root" 2>&1) || status=$?
  if [[ $expect == pass && $status -eq 0 ]] || [[ $expect == refuse && $status -eq 1 && $out == *"$planted"* ]]; then
    echo "ok   $gate — $what"
  else
    echo "FAIL $gate — $what (expected $expect, exit $status)"
    sed 's/^/     /' <<<"$out"
    fails=$((fails + 1))
  fi
}

# case_root <gate> <description> <expected text> <setup> — a root missing a
# directory or holding no .ts file must be refused (a gate reading nothing
# passes nothing).
case_root() {
  local gate=$1 what=$2 expected=$3 setup=$4
  local root="$work/case$((n += 1))"
  mkdir -p "$root"
  (cd "$root" && eval "$setup")
  local out status=0
  out=$("$here/$gate" "$root" 2>&1) || status=$?
  if [[ $status -eq 1 && $out == *"$expected"* ]]; then
    echo "ok   $gate — $what"
  else
    echo "FAIL $gate — $what (expected a refusal naming \"$expected\", exit $status)"
    sed 's/^/     /' <<<"$out"
    fails=$((fails + 1))
  fi
}

# --- english-literals.sh (#760) ---------------------------------------------
G=english-literals.sh
case_ $G refuse 'getByText with an English literal' \
  'helpers/planted.ts=export const f = (p) => p.getByText("Delete");'
case_ $G refuse "getByRole name, single-quoted, over two lines" \
  "helpers/planted.ts=export const f = (p) => p.getByRole('button', {
  name: 'Save',
});"
case_ $G refuse 'hasText with a template literal' \
  'helpers/planted.ts=export const f = (p) => p.locator("li", { hasText: `Edit` });'
case_ $G refuse 'toContainText with an English literal' \
  'helpers/planted.ts=export const f = async (l) => expect(l).toContainText("Saved");'
case_ $G refuse 'toHaveText with an English literal' \
  'helpers/planted.ts=export const f = async (l) => expect(l).toHaveText("Done");'
case_ $G refuse ':has-text() inside a selector' \
  "helpers/planted.ts=export const f = (p) => p.locator('button:has-text(\"Return\")');"
case_ $G refuse 'text= selector' \
  'helpers/planted.ts=export const f = (p) => p.locator("text=Edit");'
case_ $G pass 'bilingual regexes, variables, interpolations and letterless literals' \
  'helpers/planted.ts=export const f = async (p, name, l) => {
  await p.getByRole("button", { name: /^(Edit|Modifier) / }).click();
  await p.getByText(/Saved|Enregistré/i).click();
  await p.locator("li", { hasText: name }).click();
  await p.locator("li").filter({ hasText: new RegExp(`^${name}$`) }).click();
  await p.locator(`text=${name}`).click();
  await expect(l).toHaveText("99+");
  await p.setInputFiles({ name: "cover.png" });
  // getByText("Delete") in a comment is ignored
};'

case_ $G refuse 'text= after a selector chain' \
  'helpers/planted.ts=export const f = (p) => p.locator("li >> text=Edit");'
case_ $G refuse 'unquoted :has-text()' \
  'helpers/planted.ts=export const f = (p) => p.locator("button:has-text(Edit)");'
case_ $G refuse 'new RegExp from a one-language string' \
  'helpers/planted.ts=export const f = (p) => p.getByText(new RegExp("Delete", "i"));'
case_ $G refuse 'an array of English strings' \
  'helpers/planted.ts=export const f = async (l) => expect(l).toHaveText(["Done", "Saved"]);'
case_ $G refuse 'getByAltText with an English literal' \
  'helpers/planted.ts=export const f = (p) => p.getByAltText("Cover");'
case_ $G refuse 'a quote inside a regex does not hide the next matcher' \
  "helpers/planted.ts=export const f = async (p) => {
  await p.getByText(/Nom d'utilisateur|User name/).click();
  await p.getByText(\"Delete\").click();
};"
case_ $G pass 'bilingual RegExp and arrays, comments trailing or in blocks' \
  "helpers/planted.ts=export const f = async (p, l) => {
  await p.getByText(new RegExp(\"Delete|Supprimer\", \"i\")).click();
  await expect(l).toHaveText([/Done|Fait/, /Saved|Enregistré/]);
  await p.getByText(/Nom d'utilisateur|User name/).click(); // getByText(\"Delete\")
  /* getByRole('button', { name: 'Save' })
     toHaveText(\"Done\") */
  await p.locator(\"li >> text=\${name}\").click();
};"
case_root $G 'a root without helpers/' 'no helpers/ directory' 'mkdir specs'
case_root $G 'a helpers/ holding no .ts file' 'no .ts file read' 'mkdir helpers && touch helpers/readme.md'

# --- modal-confirm-clicks.sh (#723) -----------------------------------------
G=modal-confirm-clicks.sh
case_ $G refuse 'click chained on [data-modal-confirm]' \
  'specs/journeys/planted.spec.ts=await page.locator("#modal-slot dialog[open] [data-modal-confirm]").click();'
case_ $G refuse 'click chained over several lines' \
  'specs/journeys/planted.spec.ts=await dialog
  .locator("[data-modal-confirm]")
  .click();'
case_ $G refuse 'click on a variable bound to the Confirm' \
  'specs/journeys/planted.spec.ts=const confirm = dialog.locator("[data-modal-confirm]");
await expect(confirm).toBeEnabled();
await confirm.click();'
case_ $G refuse 'click on an #admin-modal-slot submit' \
  "helpers/planted.ts=await page.locator('#admin-modal-slot dialog[open] button[type=\"submit\"]').click();"
case_ $G pass 'confirmModal, and assertions on the Confirm' \
  'specs/journeys/planted.spec.ts=const confirm = dialog.locator("[data-modal-confirm]");
await expect(confirm).toBeEnabled();
await expect(dialog.locator("[data-modal-confirm]")).toHaveText(/Accept|Accepter/);
await confirmModal(page, dialog);
// await page.locator("[data-modal-confirm]").click(); in a comment is ignored'
case_ $G pass 'the helper itself' \
  'specs/journeys/other.spec.ts=await confirmModal(page);' \
  'helpers/modal.ts=const confirm = dialog.locator("[data-modal-confirm]");
await confirm.click();'

case_ $G refuse 'click through a constant holding the Confirm selector' \
  'specs/journeys/planted.spec.ts=const CONFIRM = "#modal-slot dialog[open] [data-modal-confirm]";
test("t", async ({ page }) => {
  await page.locator(CONFIRM).click();
});'
case_ $G refuse 'submit of a bound #admin-modal-slot dialog' \
  "specs/journeys/planted.spec.ts=const modal = page.locator('#admin-modal-slot dialog[open]');
await expect(modal).toBeVisible();
await modal.locator('button[type=\"submit\"]').click();"
case_ $G refuse 'press Enter on a bound Confirm' \
  'specs/journeys/planted.spec.ts=const confirm = dialog.locator("[data-modal-confirm]");
await confirm.press("Enter");'
case_ $G refuse 'tap on a bound Confirm' \
  'specs/journeys/planted.spec.ts=const confirm = dialog.locator("[data-modal-confirm]");
await confirm.tap();'
case_ $G refuse 'dispatchEvent on a bound Confirm' \
  'specs/journeys/planted.spec.ts=const confirm = dialog.locator("[data-modal-confirm]");
await confirm.dispatchEvent("click");'
case_ $G pass 'a name reused for another button in a later test' \
  'specs/journeys/planted.spec.ts=test("a", async ({ page }) => {
  const confirm = page.locator("#modal-slot dialog[open] [data-modal-confirm]");
  await expect(confirm).toBeVisible();
  await confirmModal(page);
});
test("b", async ({ page }) => {
  const confirm = page.locator("#save-button");
  await confirm.click();
});'
case_root $G 'a root without specs/' 'no specs/ directory' 'mkdir helpers'
case_root $G 'no .ts file at all' 'no .ts file read' 'mkdir specs helpers'

# --- vcode-literals.sh (#674, #713 item 4) ----------------------------------
G=vcode-literals.sh
case_ $G refuse 'a hard-coded V-code' \
  'specs/journeys/planted.spec.ts=await scan(page, "V4242");'
case_ $G refuse 'a V-code built by hand' \
  'specs/journeys/planted.spec.ts=await scan(page, `V${n}`);'
case_ $G refuse 'two specs sharing an id, double-quoted constant' \
  'specs/journeys/a.spec.ts=specVcode("QQ", 0);' \
  'specs/journeys/planted.spec.ts=const SPEC = "QQ"; specVcode(SPEC, 0);'
case_ $G refuse 'two specs sharing an id, single-quoted constant' \
  'specs/journeys/a.spec.ts=specVcode("QQ", 0);' \
  "specs/journeys/planted.spec.ts=const SPEC_ID = 'QQ'; specVcode(SPEC_ID, 0);"
case_ $G refuse "two specs sharing an id, single-quoted call" \
  'specs/journeys/a.spec.ts=specVcode("QQ", 0);' \
  "specs/journeys/planted.spec.ts=specVcode('QQ', 0);"
case_ $G pass 'two specs with their own ids' \
  'specs/journeys/a.spec.ts=specVcode("QQ", 0);' \
  "specs/journeys/planted.spec.ts=const SPEC = 'QR'; specVcode(SPEC, 0);"

case_root $G 'a root without helpers/' 'no helpers/ directory' 'mkdir specs'
case_root $G 'no .ts file at all' 'no .ts file read' 'mkdir specs helpers'

echo "$n cases, $fails wrong verdict(s)"
[[ $fails -eq 0 ]]
