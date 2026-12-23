import { expect, test } from "vitest";
import { colorsView } from "@/features/generate/cosmetic-views";

test("the Colors tile names the season with the palettes", () => {
  expect(colorsView({}, "vanilla")).toBeNull();
  expect(colorsView({}, "winter")).toEqual({
    meta: "1 set",
    chips: ["Season: Winter"],
  });
  expect(colorsView({}, "snowstorm")?.chips).toEqual([
    "Season: Winter, Snowstorm",
  ]);
  expect(colorsView({ bow: "random", hair: "vanilla" }, "random")).toEqual({
    meta: "2 set",
    chips: ["Season: Random", "bow: Random"],
  });
});
