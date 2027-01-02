import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "vitest";
import { KNOWN, LOOKS } from "@/lib/checks/status-looks";
import { luminance } from "@/lib/colors";

/** The theme file, where every standing's colour is set. */
const CSS = join(__dirname, "..", "..", "styles", "globals.css");

/** Each theme's block, as the file names it. */
const THEMES = [
  { name: "Daylight", block: ":root" },
  { name: "Night", block: ".dark" },
] as const;

/** A theme's value for `name`. */
function token(block: string, name: string) {
  const body =
    new RegExp(`${block.replace(".", "\\.")}\\s*\\{([^}]*)\\}`).exec(
      readFileSync(CSS, "utf8"),
    )?.[1] ?? "";
  const value = new RegExp(`--${name}:\\s*(#[0-9a-f]{6})`).exec(body)?.[1];
  if (!value) throw new Error(`${name} isn't a plain colour in ${block}`);
  return value;
}

/** A `#rrggbb` as CIE L*a*b*: the space where equal distance reads as
 * equally different to the eye. */
function lab(hex: string): [number, number, number] {
  const channel = (i: number) => Number.parseInt(hex.slice(i, i + 2), 16) / 255;
  const lin = (c: number) =>
    c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  const r = lin(channel(1));
  const g = lin(channel(3));
  const b = lin(channel(5));
  const f = (t: number) =>
    t > 216 / 24389 ? Math.cbrt(t) : (841 / 108) * t + 4 / 29;
  const x = f((r * 0.4124564 + g * 0.3575761 + b * 0.1804375) / 0.95047);
  const y = f(r * 0.2126729 + g * 0.7151492 + b * 0.072175);
  const z = f((r * 0.0193339 + g * 0.119192 + b * 0.9503041) / 1.08883);
  return [116 * y - 16, 500 * (x - y), 200 * (y - z)];
}

/** How far two colours sit in L*a*b*. */
function apart(a: string, b: string) {
  const [la, aa, ba] = lab(a);
  const [lb, ab, bb] = lab(b);
  return Math.hypot(la - lb, aa - ab, ba - bb);
}

/** WCAG's contrast ratio against a background. */
function contrast(a: string, b: string) {
  const la = luminance(a) ?? 0;
  const lb = luminance(b) ?? 0;
  const hi = Math.max(la, lb);
  const lo = Math.min(la, lb);
  return (hi + 0.05) / (lo + 0.05);
}

/** A text class's token: `text-have-ink` is set by `--have-ink`. */
const tokenOf = (className: string) => className.replace(/^text-/, "");

/** Every standing's look: the tab's, the map's and a heading's alike. */
const STANDINGS = [...Object.values(LOOKS), KNOWN];

/** The `@theme inline` block, where a token becomes a `text-*` utility. A
 * standing whose token has no line here draws in no colour at all, and the
 * distance tests above still pass. */
const utilities = () =>
  /@theme\s+inline\s*\{([^}]*)\}/.exec(readFileSync(CSS, "utf8"))?.[1] ?? "";

test("each standing draws in a colour of its own", () => {
  const colours = STANDINGS.map((l) => l.className);
  expect(new Set(colours).size).toBe(colours.length);
});

test("each standing's colour is a utility the app can draw with", () => {
  const theme = utilities();
  for (const { className } of STANDINGS) {
    const token = tokenOf(className);
    expect(theme).toContain(`--color-${token}: var(--${token})`);
  }
});

for (const { name, block } of THEMES) {
  test(`what Link has and what's available read apart, in ${name}`, () => {
    const have = token(block, tokenOf(LOOKS.done.className));
    const open = token(block, tokenOf(LOOKS.in_logic.className));
    const surface = token(block, "surface");

    // Measured: 77 in Daylight, 67 in Night. The pair this replaced sat at
    // 55 and 60, which is what reads as the same colour at a pin's size.
    expect(apart(have, open)).toBeGreaterThanOrEqual(65);
    // Both carry running text (a heading's count), so each holds WCAG's
    // text floor on its own surface.
    for (const colour of [have, open]) {
      expect(contrast(colour, surface)).toBeGreaterThanOrEqual(4.5);
    }
  });
}
