import { expect, test } from "vitest";
import type { GameLink } from "@/bindings";
import { linkMarks } from "@/features/map-view/game-link-marks";

const link = (patch: Partial<GameLink>): GameLink => ({
  from: 1,
  to: 2,
  via: "walk",
  floor: "B1",
  at: [0, 0],
  lands: "B1",
  land: [0, 0],
  up: false,
  ...patch,
});

test("both ways through one doorway share a label, their ways listed", () => {
  const marks = linkMarks(
    [
      link({ at: [0, 0] }),
      link({ from: 2, to: 1, at: [1, 0] }),
      link({ via: "climb", at: [2, 0] }),
    ],
    "B1",
  );
  expect(marks).toEqual([{ at: [1, 0], text: "1⇄2 climb/walk", via: "climb" }]);
});

test("the same rooms meeting far apart get a label each", () => {
  const marks = linkMarks([link({ at: [0, 0] }), link({ at: [10, 0] })], "B1");
  expect(marks.map((m) => m.text)).toEqual(["1→2 walk", "1→2 walk"]);
});

test("a pit is labelled on its floor by the room below, and below by where it lands", () => {
  const pit = link({ to: 9, via: "drop", lands: "B2", land: [5, 5] });
  expect(linkMarks([pit], "B1")).toEqual([
    { at: [0, 0], text: "↓ 9 drop", via: "drop" },
  ]);
  expect(linkMarks([pit], "B2")).toEqual([
    { at: [5, 5], text: "↓ from 1 drop", via: "drop" },
  ]);
});
