import { expect, test } from "vitest";
import type { Row } from "@/bindings";
import { statusLabel } from "@/lib/checks/rows";
import { statusOf } from "@/lib/map/levels";
import { heroRounds, lastStep, reach, stepRows } from "@/lib/map/steps";
import { row } from "@/routes/checks/fixture";

/** A bench row: in logic where the playthrough reaches it, in `round`. */
const bench = (
  hash: string,
  round: number | null,
  hero = false,
  reached = true,
): Row => {
  const r = row(hash, "Fake Field", `Check ${hash}`, {
    status: reached ? "in_logic" : "unknown",
  });
  return { ...r, spot: { ...r.spot, round, hero } };
};

const rows = [
  bench("1", 1),
  bench("2", 2, true),
  bench("3", 2),
  bench("4", 4, true),
  bench("5", 5),
  bench("6", null),
  bench("7", null, false, false),
];

/** What each check shows as at `step`, by hash. */
const at = (step: number, hero = false) =>
  Object.fromEntries(
    stepRows(rows, step, hero).map((r) => {
      const status = statusOf(r);
      return [
        r.spot.hash,
        typeof status === "string" ? status : statusLabel(status),
      ];
    }),
  );

test("the start has nothing collected, and lights round 1", () => {
  expect(at(0)).toEqual({
    "1": "in_logic",
    "2": "unknown",
    "3": "unknown",
    "4": "unknown",
    "5": "unknown",
    "6": "in_logic",
    "7": "Never reached",
  });
});

test("a step collects its rounds, lights the next and locks the rest", () => {
  expect(at(2)).toEqual({
    "1": "done",
    "2": "done",
    "3": "done",
    // Round 3 holds no check, so nothing is lit.
    "4": "unknown",
    "5": "unknown",
    "6": "in_logic",
    "7": "Never reached",
  });
  expect(at(3)["4"]).toBe("in_logic");
  expect(at(5)).toMatchObject({ "4": "done", "5": "done" });
});

test("a check no round holds, and one never reached, keep their look at every step", () => {
  for (const step of [0, 1, 3, 5]) {
    expect(at(step)["6"]).toBe("in_logic");
    expect(at(step)["7"]).toBe("Never reached");
  }
});

test("hero only steps through the rounds that hold a hero check", () => {
  expect(heroRounds(rows)).toEqual([2, 4]);
  expect(lastStep(rows, 5, false)).toBe(5);
  expect(lastStep(rows, 5, true)).toBe(2);
  expect(reach(rows, 0, true)).toEqual({ done: 0, next: 2 });
  expect(reach(rows, 1, true)).toEqual({ done: 2, next: 4 });
  expect(reach(rows, 2, true)).toEqual({ done: 4, next: null });
  // A step past the last stays on it.
  expect(reach(rows, 9, true)).toEqual({ done: 4, next: null });
  expect(at(1, true)).toMatchObject({
    "1": "done",
    "2": "done",
    "4": "in_logic",
  });
});

test("a row that looks as it did at the last step is the same row", () => {
  const before = stepRows(rows, 2, false);
  const after = stepRows(rows, 3, false);
  expect(after[0]).toBe(before[0]);
  expect(after[3]).not.toBe(before[3]);
  expect(after[5]).toBe(rows[5]);
});

test("a collected check shows what it held, and the raw rows are left alone", () => {
  const [first] = stepRows(rows, 1, false);
  expect(first?.checked).toBe(true);
  expect(rows[0]?.checked).toBe(false);
});
