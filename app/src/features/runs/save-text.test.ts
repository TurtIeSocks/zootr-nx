import { expect, test } from "vitest";
import {
  clockFor,
  savedAt,
  slotText,
  whyText,
} from "@/features/runs/save-text";

test("play time reads as a clock", () => {
  expect(clockFor(7_246)).toBe("2:00:46");
  expect(clockFor(59)).toBe("0:00:59");
  expect(clockFor(36_000)).toBe("10:00:00");
});

test("a slot reads its label, play time and when it was saved", () => {
  const saved = new Date(2026, 11, 10, 0, 1).getTime() / 1000;
  expect(savedAt(saved)).toBe("Dec 10 00:01");
  expect(slotText({ slot: 5, label: "Slot 5", played: 7_246, saved })).toBe(
    "Slot 5 · 2:00:46 · saved Dec 10 00:01",
  );
  expect(slotText({ slot: 4, label: "Slot 4", played: null, saved })).toBe(
    "Slot 4 · saved Dec 10 00:01",
  );
});

test("a snapshot's why reads in words, an unknown one as it is", () => {
  expect(whyText("launch")).toBe("Before a launch");
  expect(whyText("fake")).toBe("fake");
});
