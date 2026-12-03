import { expect, test } from "vitest";
import { hhmm, isDay } from "@/lib/clock";

test("the game's day is the Sun's Song's pair", () => {
  expect(isDay(6)).toBe(true);
  expect(isDay(19)).toBe(true);
  expect(isDay(20)).toBe(false);
  expect(isDay(5)).toBe(false);
  expect(isDay(0)).toBe(false);
});

test("the clock reads four digits", () => {
  expect(hhmm({ hour: 14, minute: 32 })).toBe("14:32");
  expect(hhmm({ hour: 5, minute: 0 })).toBe("05:00");
});
