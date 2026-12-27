import { expect, test } from "vitest";
import {
  type Ends,
  pathsOf,
  runOf,
  type Stand,
  throughOf,
} from "@/lib/map/arrows";
import { type Corner, inRings } from "@/lib/map/rings";

/** A zone `w` wide and 40 high from (`x`, 0), its label in its middle. */
const zone = (x: number, w = 40): Stand => ({
  at: [x + w / 2, 20],
  rings: [
    [
      [x, 0],
      [x + w, 0],
      [x + w, 40],
      [x, 40],
    ],
  ],
});

const lane = (nth: number, of: number) => ({ nth, of, bow: 0.15 });

const isIn = (z: Stand, p: Corner) => inRings(z.rings, p);

test("between zones that meet it's a short arrow over their border, from the one into the other", () => {
  const [a, b] = [zone(0), zone(40)];
  for (const [from, to] of [
    [a, b],
    [b, a],
  ] as const) {
    const { ends, bow } = runOf(from, to, lane(0, 1), 1);
    expect(bow).toBe(0);
    expect(isIn(from, ends[0]) && isIn(to, ends[1])).toBe(true);
    expect(Math.abs(ends[1][0] - ends[0][0])).toBeCloseTo(3.2);
    expect(ends[1][1]).toBeCloseTo(ends[0][1]);
  }
});

test("each over one border is apart from the rest and from the plus on it", () => {
  const at = [0, 1, 2].map(
    (nth) => runOf(zone(0), zone(40), lane(nth, 3), 1).ends[0][1],
  );
  const all = [10, ...at].sort((x, y) => x - y);
  for (const [i, z] of all.entries())
    if (i > 0) expect(z - (all[i - 1] ?? 0)).toBeGreaterThan(1.7);
});

test("in a thin zone it's shorter, and still ends inside", () => {
  const [a, thin] = [zone(0), zone(40, 1)];
  const { ends } = runOf(a, thin, lane(0, 1), 1);
  expect(isIn(thin, ends[1])).toBe(true);
});

test.each([
  ["zones apart", zone(60)],
  ["a room, which has no outline", { at: [80, 20] as Corner, rings: [] }],
])("to %s it goes from label to label, bowed", (_, to) => {
  const { ends, bow } = runOf(zone(0), to, lane(0, 1), 1);
  expect(bow).toBe(0.15);
  expect(ends[0][0]).toBeCloseTo(21.6);
  expect(ends[1][0]).toBeCloseTo(78.4);
});

test("one that goes both ways has a head on each end, pointing out", () => {
  const ends: Ends = [
    [0, 0],
    [10, 0],
  ];
  const one = pathsOf(throughOf({ ends, bow: 0 }), { size: 1, both: false });
  expect(one.heads).toMatch(/^M10 0L9 [^M]*Z$/);
  const two = pathsOf(throughOf({ ends, bow: 0 }), { size: 1, both: true });
  expect(two.heads).toMatch(/^M0 0L1 .*ZM10 0L9 .*Z$/);
  expect(two.line.startsWith("M0.8 0Q")).toBe(true);
});

test("one dragged to nothing still draws", () => {
  const ends: Ends = [
    [5, 5],
    [5, 5],
  ];
  const { line, heads } = pathsOf(throughOf({ ends, bow: 0 }), {
    size: 1,
    both: true,
  });
  expect(line + heads).not.toContain("NaN");
});
