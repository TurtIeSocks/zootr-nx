import { expect, test } from "vitest";
import type { GameLink } from "@/bindings";
import { linkMarks } from "@/features/map-view/game-link-marks";

const link = (patch: Partial<GameLink>): GameLink => ({
  from: 1,
  to: 2,
  via: "walk",
  floor: "B1",
  at: [0, 0, 0],
  lands: "B1",
  land: [0, 0, 0],
  up: false,
  gate: null,
  ...patch,
});

test("both ways through one doorway share a dot, coloured by its rarest way", () => {
  const marks = linkMarks(
    [
      link({ at: [0, 0, 0] }),
      link({ from: 2, to: 1, at: [1, 0, 0] }),
      link({ via: "climb", at: [2, 0, 0] }),
    ],
    "B1",
  );
  expect(marks).toEqual([
    {
      id: "B1@1.0,0.0",
      at: [1, 0, 0],
      title: "Rooms 1 and 2",
      lines: ["1 to 2 by walk", "2 to 1 by walk", "1 to 2 by climb"],
      via: "climb",
      glyph: "🪜",
    },
  ]);
});

test("a way met at several points close together is one line, counted", () => {
  const [mark] = linkMarks(
    [link({ at: [0, 0, 0] }), link({ at: [1, 0, 0] }), link({ via: "drop" })],
    "B1",
  );
  expect(mark?.lines).toEqual(["1 to 2 by walk ×2", "1 to 2 by drop"]);
});

test("the same rooms meeting far apart get a dot each", () => {
  const marks = linkMarks(
    [link({ at: [0, 0, 0] }), link({ at: [10, 0, 0] })],
    "B1",
  );
  expect(marks.map((m) => m.id)).toEqual(["B1@0.0,0.0", "B1@10.0,0.0"]);
});

test("a pit is a lettered dot on its floor, and one below where Link lands, each opening the other", () => {
  const pit = link({
    to: 9,
    via: "drop",
    lands: "B2",
    land: [5, 0, 5],
    gate: 1,
  });
  const [above] = linkMarks([pit], "B1");
  const [below] = linkMarks([pit], "B2");
  expect(above).toMatchObject({
    title: "B: Down to B2",
    lines: ["1 to 9 by drop, to B2"],
    glyph: "⬇️",
    letter: "B",
    other: { floor: "B2", id: below?.id },
  });
  expect(below).toMatchObject({
    at: [5, 0, 5],
    title: "B: Down from B1",
    lines: ["1 to 9 by drop, from B1"],
    glyph: "🪂",
    letter: "B",
    other: { floor: "B1", id: above?.id },
  });
});

test("every room's drop into one pit shares its dot, however far apart", () => {
  const into = (from: number, [x, z]: [number, number]) =>
    link({
      from,
      to: 9,
      via: "drop",
      lands: "B2",
      at: [x, 0, z],
      land: [x, 0, z],
      gate: 0,
    });
  const marks = linkMarks([into(1, [0, 0]), into(5, [8, 0])], "B1");
  expect(marks).toHaveLength(1);
  expect(marks[0]?.lines).toEqual([
    "1 to 9 by drop, to B2",
    "5 to 9 by drop, to B2",
  ]);
});

test("a ladder both ways is one dot on each floor", () => {
  const down = link({
    to: 8,
    via: "climb",
    lands: "B2",
    land: [0, 0, 1],
    gate: 0,
  });
  const up = link({
    from: 8,
    to: 1,
    via: "climb",
    floor: "B2",
    at: [0, 0, 1],
    lands: "B1",
    up: true,
    gate: 0,
  });
  expect(linkMarks([down, up], "B1")).toHaveLength(1);
  expect(linkMarks([down, up], "B2")).toHaveLength(1);
});

test("letters run A to Z, then on with a number", async () => {
  const { letterOf } = await import("@/features/map-view/game-link-marks");
  expect([0, 25, 26, 27].map(letterOf)).toEqual(["A", "Z", "A2", "B2"]);
});
