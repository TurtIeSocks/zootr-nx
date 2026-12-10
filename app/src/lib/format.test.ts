import { expect, test } from "vitest";
import {
  ago,
  count,
  seedOrCode,
  shuffled,
  splitLines,
  tickedAt,
  when,
} from "@/lib/format";

test("a seed is its digits, a share code is kept whole", () => {
  expect(seedOrCode(" 48-29 13 ")).toBe("482913");
  expect(seedOrCode(" ZR1-abc ")).toBe("ZR1-abc");
  expect(seedOrCode(" ZR2-abc ")).toBe("ZR2-abc");
  expect(seedOrCode(" ZRS-abc ")).toBe("ZRS-abc");
});

test("lines are trimmed and blank ones dropped", () => {
  expect(splitLines(" a=1 \n\n  \nb=2")).toEqual(["a=1", "b=2"]);
});

test("a seed counts its shuffled checks, and its kept ones when any", () => {
  const seed = { chests: 1667, changed: 1303 };
  expect(shuffled({ ...seed, kept: 0 })).toEqual({
    value: 1667,
    text: "1667 checks shuffled",
  });
  expect(shuffled({ chests: 138, changed: 1, kept: 138 })).toEqual({
    value: 0,
    text: "0 of 138 checks shuffled · 138 kept vanilla",
  });
  expect(shuffled({ ...seed, kept: null }).text).toBe(
    "1303 of 1667 checks changed",
  );
});

test("a count says one or many", () => {
  expect(count(1, "flag")).toBe("1 flag");
  expect(count(2, "flag")).toBe("2 flags");
});

test("a time reads as how long ago it was", () => {
  const now = 10 * 86_400_000;
  expect(ago(now - 20_000, now)).toBe("just now");
  expect(ago(now - 3 * 60_000, now)).toBe("3m ago");
  expect(ago(now - 2 * 3_600_000, now)).toBe("2h ago");
  expect(ago(now - 4 * 86_400_000, now)).toBe("4d ago");
});

test("a tick today shows its time alone, an older one its date too", () => {
  const at = new Date(2026, 10, 29, 21, 35).getTime() / 1000;
  const time = new Date(at * 1000).toLocaleTimeString(undefined, {
    timeStyle: "short",
  });
  expect(tickedAt(at, new Date(2026, 10, 29, 23, 0))).toBe(time);
  expect(tickedAt(at, new Date(2026, 10, 30, 8, 0))).toBe(when(at));
  expect(when(at)).toContain(time);
});
