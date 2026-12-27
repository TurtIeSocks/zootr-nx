import { expect, test } from "vitest";
import { arrowAt, arrowsOf } from "@/features/map-view/link-arrows";
import { HALL, link } from "@/test/room-card";

/** A link from zone `from` to zone `to` of the hall, by `via`. */
const way = (from: string, to: string, via: string, needs = "always") =>
  link([2, from, HALL], [2, to], via, needs);

/** The same, as derive guessed it. */
const guess = (from: string, to: string, via: string, needs = "always") =>
  link([2, from, HALL], [2, to], via, needs, true);

const shown = (links: Parameters<typeof arrowsOf>[0]) =>
  arrowsOf(links).map(({ ways, back }) => [
    ways.map((l) => l.via).join(),
    back !== null,
  ]);

test("two of yours that make a pair are one arrow, and another way beside them its own", () => {
  const links = [
    way("b", "c", "jump", "hover-jump"),
    way("b", "c", "dive", "dive"),
    way("c", "b", "jump", "hover-jump"),
  ];
  expect(shown(links)).toEqual([
    ["jump", true],
    ["dive", false],
  ]);
  const [jump, dive] = arrowsOf(links);
  expect(jump?.lane).toEqual({ nth: 0, of: 2, bow: 0 });
  expect(dive?.lane).toEqual({ nth: 1, of: 2, bow: 0.15 });
  // Each way of the pair names it.
  expect(arrowAt(links, "2:b>2:c:jump")?.key).toBe(jump?.key);
  expect(arrowAt(links, "2:c>2:b:jump")?.key).toBe(jump?.key);
});

test.each([
  ["rule", { needs: "bombs", off: false }],
  ["switch", { needs: "always", off: true }],
])("two whose %s differs are an arrow each", (_, { needs, off }) => {
  const back = { ...way("c", "b", "walk", needs), off };
  expect(shown([way("b", "c", "walk"), back])).toEqual([
    ["walk", false],
    ["walk", false],
  ]);
});

test("derive's from one part to another share an arrow, unless one was placed", () => {
  const links = [guess("b", "c", "walk"), guess("b", "c", "drop")];
  expect(shown(links)).toEqual([["walk,drop", false]]);
  expect(
    shown([...links, guess("c", "b", "walk"), guess("c", "b", "drop")]),
  ).toEqual([["walk,drop", true]]);
  const [walk, drop] = links;
  if (!walk || !drop) throw new Error("no links");
  const placed = {
    ...drop,
    ends: [
      [0, 0],
      [1, 1],
    ] as [[number, number], [number, number]],
  };
  expect(shown([walk, placed])).toEqual([
    ["walk", false],
    ["drop", false],
  ]);
});
