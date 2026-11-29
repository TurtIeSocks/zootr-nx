import { expect, test } from "vitest";
import {
  formatHsl,
  formatHwb,
  formatOklab,
  formatOklch,
  formatRgb,
  parseHex,
  parseOklab,
  parseOklch,
} from "./color-picker.helpers";

test("every hex length reads, a short one doubling its digits", () => {
  expect(parseHex("#f00")).toEqual({ r: 1, g: 0, b: 0, a: 1 });
  expect(parseHex("#f008")).toEqual({ r: 1, g: 0, b: 0, a: 0x88 / 255 });
  expect(parseHex("#ff0000")).toEqual({ r: 1, g: 0, b: 0, a: 1 });
  expect(parseHex("#ff000080")).toEqual({ r: 1, g: 0, b: 0, a: 0x80 / 255 });
  expect(parseHex("#fffff")).toBeNull();
});

test("percentages read against each channel's own range", () => {
  expect(parseOklch("oklch(62% 50% 240 / 80%)")).toEqual({
    l: 0.62,
    c: 0.2,
    h: 240,
    a: 0.8,
  });
  expect(parseOklab("oklab(50% -25% 0.1)")).toEqual({
    l: 0.5,
    a: -0.1,
    b: 0.1,
    alpha: 1,
  });
});

test("an opaque color closes bare, a translucent one with its alpha", () => {
  expect(formatOklch({ l: 0.5, c: 0.1, h: 20, a: 1 })).toBe(
    "oklch(0.5 0.1 20)",
  );
  expect(formatOklch({ l: 0.5, c: 0.1, h: 20, a: 0.12345 })).toBe(
    "oklch(0.5 0.1 20 / 12.345%)",
  );
  expect(formatOklab({ l: 0.5, c: 0, h: 0, a: 0.5 })).toBe(
    "oklab(0.5 0 0 / 50%)",
  );
  expect(formatRgb({ l: 0.5, c: 0, h: 0, a: 0.504 })).toMatch(/ \/ 50%\)$/);
  expect(formatHsl({ l: 0.5, c: 0, h: 0, a: 1 })).toMatch(/%\)$/);
  expect(formatHwb({ l: 0.5, c: 0, h: 0, a: 0.25 })).toMatch(/ \/ 25%\)$/);
});
