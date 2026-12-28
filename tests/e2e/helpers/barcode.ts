/**
 * Barcode images for the camera scan specs (`camera-scan.spec.ts`).
 *
 * Two symbologies, the two mybibli reads (manual, "Hardware: barcode
 * scanner"): EAN-13 for ISBNs and Code-128 for V- and L-labels. Each is
 * returned as a module string — `"1"` a bar module, `"0"` a space module —
 * that `writeY4m` turns into a still video for Chromium's fake camera
 * (`--use-file-for-fake-video-capture`), and that a spec can draw on a
 * canvas in the page.
 *
 * Written from the symbology specifications, independently of the
 * decoders under test.
 */
import { mkdirSync, writeFileSync, existsSync } from "fs";
import { dirname } from "path";

// EAN-13 digit encodings (ISO/IEC 15420): L and G for the left half, R for
// the right; the first digit picks the L/G parity of the left six.
const EAN_L = ["0001101", "0011001", "0010011", "0111101", "0100011", "0110001", "0101111", "0111011", "0110111", "0001011"];
const EAN_G = ["0100111", "0110011", "0011011", "0100001", "0011101", "0111001", "0000101", "0010001", "0001001", "0010111"];
const EAN_R = ["1110010", "1100110", "1101100", "1000010", "1011100", "1001110", "1010000", "1000100", "1001000", "1110100"];
const EAN_PARITY = ["LLLLLL", "LLGLGG", "LLGGLG", "LLGGGL", "LGLLGG", "LGGLLG", "LGGGLL", "LGLGLG", "LGLGGL", "LGGLGL"];

/** The 95 modules of an EAN-13 symbol (guards included, no quiet zone). */
export function ean13Modules(code: string): string {
  if (!/^\d{13}$/.test(code)) throw new Error(`EAN-13 needs 13 digits, got "${code}"`);
  const d = (i: number): number => Number(code[i]);
  const parity = EAN_PARITY[d(0)]!;
  let out = "101";
  for (let i = 1; i <= 6; i++) out += (parity[i - 1] === "L" ? EAN_L : EAN_G)[d(i)]!;
  out += "01010";
  for (let i = 7; i <= 12; i++) out += EAN_R[d(i)]!;
  return out + "101";
}

/**
 * The modules of a UPC-A symbol: the EAN-13 symbol of the same code with a
 * leading 0 (the two are drawn identically).
 */
export function upcAModules(code: string): string {
  if (!/^\d{12}$/.test(code)) throw new Error(`UPC-A needs 12 digits, got "${code}"`);
  return ean13Modules(`0${code}`);
}

// Code-128 symbol widths (ISO/IEC 15417, values 0–106): bar, space, bar,
// space, bar, space (the stop, 106, has a seventh element, its final bar).
const CODE128_WIDTHS = (
  "212222,222122,222221,121223,121322,131222,122213,122312,132212,221213," +
  "221312,231212,112232,122132,122231,113222,123122,123221,223211,221132," +
  "221231,213212,223112,312131,311222,321122,321221,312212,322112,322211," +
  "212123,212321,232121,111323,131123,131321,112313,132113,132311,211313," +
  "231113,231311,112133,112331,132131,113123,113321,133121,313121,211331," +
  "231131,213113,213311,213131,311123,311321,331121,312113,312311,332111," +
  "314111,221411,431111,111224,111422,121124,121421,141122,141221,112214," +
  "112412,122114,122411,142112,142211,241211,221114,413111,241112,134111," +
  "111242,121142,121241,114212,124112,124211,411212,421112,421211,212141," +
  "214121,412121,111143,111341,131141,114113,114311,411113,411311,113141," +
  "114131,311141,411131,211412,211214,211232,2331112"
).split(",");
const CODE128_START_B = 104;
const CODE128_STOP = 106;

/** The modules of a Code-128 (code set B) symbol, no quiet zone. */
export function code128Modules(text: string): string {
  const values = [CODE128_START_B];
  for (const ch of text) {
    const v = ch.charCodeAt(0) - 32;
    if (v < 0 || v > 95) throw new Error(`Code-128 B cannot encode "${ch}"`);
    values.push(v);
  }
  let sum = CODE128_START_B;
  for (let i = 1; i < values.length; i++) sum += i * values[i]!;
  values.push(sum % 103, CODE128_STOP);
  let out = "";
  for (const v of values) {
    CODE128_WIDTHS[v]!.split("").forEach((w, i) => {
      out += (i % 2 === 0 ? "1" : "0").repeat(Number(w));
    });
  }
  return out;
}

/** Frame size of the fake camera video. */
export const FAKE_CAMERA_WIDTH = 640;
export const FAKE_CAMERA_HEIGHT = 480;

/**
 * Write a one-frame Y4M video (4:2:0) showing `modules` as a barcode
 * centred on a white page — Chromium loops it as the camera feed. Idempotent:
 * every worker loads the config, the content depends on `modules` only.
 */
export function writeY4m(path: string, modules: string, modulePx = 3): string {
  const W = FAKE_CAMERA_WIDTH;
  const H = FAKE_CAMERA_HEIGHT;
  const barWidth = modules.length * modulePx;
  if (barWidth > W - 40) throw new Error("barcode wider than the frame");
  const y = Buffer.alloc(W * H, 235); // video white
  const left = Math.floor((W - barWidth) / 2);
  const top = Math.floor(H * 0.3);
  const bottom = Math.floor(H * 0.7);
  for (let m = 0; m < modules.length; m++) {
    if (modules[m] !== "1") continue;
    for (let row = top; row < bottom; row++) {
      y.fill(16, row * W + left + m * modulePx, row * W + left + (m + 1) * modulePx); // video black
    }
  }
  const chroma = Buffer.alloc((W / 2) * (H / 2) * 2, 128);
  const header = Buffer.from(`YUV4MPEG2 W${W} H${H} F10:1 Ip A1:1 C420jpeg\nFRAME\n`, "ascii");
  if (!existsSync(dirname(path))) mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, Buffer.concat([header, y, chroma]));
  return path;
}
