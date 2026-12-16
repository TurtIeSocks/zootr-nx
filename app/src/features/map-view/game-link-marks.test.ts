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

test("both ways through one doorway share a dot, coloured by its rarest way", () => {
  const marks = linkMarks(
    [
      link({ at: [0, 0] }),
      link({ from: 2, to: 1, at: [1, 0] }),
      link({ via: "climb", at: [2, 0] }),
    ],
    "B1",
  );
  expect(marks).toEqual([
    {
      id: "B1@1.0,0.0",
      at: [1, 0],
      title: "Rooms 1 and 2",
      lines: ["1 to 2 by walk", "2 to 1 by walk", "1 to 2 by climb"],
      via: "climb",
      glyph: "🪜",
    },
  ]);
});

test("the same rooms meeting far apart get a dot each", () => {
  const marks = linkMarks([link({ at: [0, 0] }), link({ at: [10, 0] })], "B1");
  expect(marks.map((m) => m.id)).toEqual(["B1@0.0,0.0", "B1@10.0,0.0"]);
});

test("a pit is a dot on its floor naming the room below, and one below where Link lands", () => {
  const pit = link({ to: 9, via: "drop", lands: "B2", land: [5, 5] });
  const [above] = linkMarks([pit], "B1");
  expect(above).toMatchObject({
    title: "Down to room 9",
    lines: ["1 to 9 by drop, to B2"],
    glyph: "⬇️",
  });
  const [below] = linkMarks([pit], "B2");
  expect(below).toMatchObject({
    at: [5, 5],
    title: "Down from room 1",
    lines: ["1 to 9 by drop, from B1"],
  });
});
