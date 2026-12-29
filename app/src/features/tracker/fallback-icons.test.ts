import { CircleHelp } from "lucide-react";
import { expect, test } from "vitest";
import type { Glyph } from "@/bindings";
import {
  FALLBACK_ICONS,
  fallbackIcon,
} from "@/features/tracker/fallback-icons";

test("every glyph draws its own icon, and unknown draws a question mark", () => {
  const glyphs = Object.keys(FALLBACK_ICONS) as Glyph[];
  expect(glyphs).toContain("unknown");
  for (const glyph of glyphs) expect(fallbackIcon(glyph)).toBeTruthy();
  expect(fallbackIcon("unknown")).toBe(CircleHelp);
  expect(fallbackIcon("bombs")).not.toBe(CircleHelp);
  expect(fallbackIcon("fire-arrow")).toBe(fallbackIcon("fire-medallion"));
});
