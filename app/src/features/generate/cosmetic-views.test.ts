import { expect, test } from "vitest";
import { colorsView } from "@/features/generate/cosmetic-views";

test("the Colors tile names the season with the palettes", () => {
  expect(colorsView({}, "vanilla", false)).toBeNull();
  expect(colorsView({}, "winter", false)).toEqual({
    meta: "1 set",
    chips: ["Season: Winter"],
  });
  expect(colorsView({}, "snowstorm", false)?.chips).toEqual([
    "Season: Winter, Snowstorm",
  ]);
  expect(
    colorsView({ bow: "random", hair: "vanilla" }, "random", false),
  ).toEqual({
    meta: "2 set",
    chips: ["Season: Random", "bow: Random"],
  });
});

test("the Colors tile names the Christmas lights, after the season", () => {
  expect(colorsView({ bow: "random" }, "winter", true)).toEqual({
    meta: "3 set",
    chips: ["Season: Winter", "Christmas lights", "bow: Random"],
  });
});
