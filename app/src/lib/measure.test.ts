import { expect, test } from "vitest";
import type { Ability } from "@/bindings";
import {
  type Distance,
  distance,
  line,
  reachAlong,
  verdict,
} from "@/lib/measure";

const ability = (more: Partial<Ability>): Ability => ({
  id: "fake",
  name: "Fake",
  against: "gap",
  reach: 3,
  counts: null,
  drop: null,
  height: 0,
  ...more,
});
const d = (flat: number, rise = 0): Distance => ({
  flat,
  rise,
  straight: Math.hypot(flat, rise),
});

test("a distance is flat, up and straight, to the centimetre", () => {
  expect(distance([0, 1, 0], [3, 5, 0])).toEqual({
    flat: 3,
    rise: 4,
    straight: 5,
  });
  expect(distance([0, 2.004, 0], [0, 0, 1.006])).toEqual({
    flat: 1.01,
    rise: -2,
    straight: 2.24,
  });
  expect(distance([], [3, 5, 0])).toBeNull();
});

test("a place clicked on the flat map has no height, so only the flat distance is known", () => {
  const drawn = distance([0, null, 0], [3, null, 4]);
  expect(drawn).toEqual({ flat: 5, rise: null, straight: 5 });
  if (!drawn) return;
  const says = (more: Partial<Ability>) => verdict(ability(more), drawn);
  expect(says({ reach: 5 })).toBe("reaches");
  expect(says({ reach: 5.5, counts: 4.7 })).toBe("close");
  expect(says({ reach: 4.99 })).toBe("short");
  expect(says({ against: "flat", reach: 5 })).toBe("reaches");
  expect(says({ against: "leap", reach: 9, drop: 1 })).toBe("unknown");
  expect(says({ against: "up", reach: 9 })).toBe("unknown");
  expect(says({ against: "down", reach: 9 })).toBe("unknown");
  // From the hand or not, it goes by the ground.
  expect(says({ against: "straight", reach: 5, height: 1.2 })).toBe("reaches");
  expect(
    line(
      { map: "FakeHill", child: false, drawn: true },
      [0, null, 0],
      [3, 2, 4],
      drawn,
    ),
  ).toBe(
    "FakeHill, adult, from 0.00, 0.00 to 3.00, 4.00 (x, z), drawn on the map: 5.00 m flat",
  );
});

test("a reach's mark is where the verdict turns, on the level or a slope", () => {
  const at = (more: Partial<Ability>, far: Distance) =>
    reachAlong(ability(more), far);
  expect(at({ reach: 3.2 }, d(1, -4))).toBe(3.2);
  expect(at({ against: "straight", reach: 10 }, d(3, 4))).toBeCloseTo(6);
  expect(
    at({ against: "straight", reach: 10, height: 1 }, { ...d(3), rise: null }),
  ).toBe(10);
  // From the hand: the mark's own distance is the reach.
  const flat = at({ against: "straight", reach: 10, height: 1 }, d(3, 4)) ?? 0;
  expect(Math.hypot(flat, (flat * 4) / 3 - 1)).toBeCloseTo(10);
  expect(at({ against: "up" }, d(3, 4))).toBeNull();
  expect(at({ reach: null }, d(3))).toBeNull();
});

test("a level gap reaches, comes close, or falls short", () => {
  const jump = ability({ reach: 3.2, counts: 2.72 });
  expect(verdict(jump, d(2.72))).toBe("reaches");
  expect(verdict(jump, d(2.73))).toBe("close");
  expect(verdict(jump, d(3.2))).toBe("close");
  expect(verdict(jump, d(3.21))).toBe("short");
  expect(verdict(ability({ reach: 3.9 }), d(3.9))).toBe("reaches");
});

test("a gap off the level says only what the level one settles", () => {
  const jump = ability({ reach: 3.2 });
  expect(verdict(jump, d(1, 0.3))).toBe("reaches");
  expect(verdict(jump, d(1, 0.31))).toBe("unknown");
  expect(verdict(jump, d(3.2, -4))).toBe("reaches");
  expect(verdict(jump, d(3.3, -0.3))).toBe("short");
  expect(verdict(jump, d(3.3, -0.31))).toBe("unknown");
});

test("a jump off an edge needs the drop it was measured at", () => {
  const leap = ability({ against: "leap", reach: 5.2, drop: 4.65 });
  expect(verdict(leap, d(5.2, -4.65))).toBe("reaches");
  expect(verdict(leap, d(5.2, -4.64))).toBe("unknown");
  expect(verdict(leap, d(5.21, -4.65))).toBe("unknown");
});

test("up and down are compared with the height alone", () => {
  const up = ability({ against: "up", reach: 2.08 });
  expect(verdict(up, d(9, 2.08))).toBe("reaches");
  expect(verdict(up, d(0, 2.09))).toBe("short");
  const down = ability({ against: "down", reach: 10.2 });
  expect(verdict(down, d(9, -10.2))).toBe("reaches");
  expect(verdict(down, d(0, -10.21))).toBe("short");
});

test("a weapon goes straight, a hook from the hand", () => {
  expect(verdict(ability({ against: "straight", reach: 5 }), d(3, 4))).toBe(
    "reaches",
  );
  expect(verdict(ability({ against: "straight", reach: 4.99 }), d(3, 4))).toBe(
    "short",
  );
  const hook = ability({ against: "straight", reach: 4.11, height: 1.2 });
  expect(verdict(hook, d(3, 4))).toBe("reaches");
});

test("a hand's reach ignores the height", () => {
  const hand = ability({ against: "flat", reach: 1.25 });
  expect(verdict(hand, d(1.25, 1))).toBe("reaches");
  expect(verdict(hand, d(1.26))).toBe("short");
});

test("water and what isn't measured say nothing", () => {
  expect(verdict(ability({ against: "water" }), d(0, -1))).toBeNull();
  expect(verdict(ability({ reach: null }), d(1))).toBeNull();
});

test("the line for a note names the map, the age, the points and the way", () => {
  const from = [0, 1, 0];
  const to = [3, -3, 0];
  const far = distance(from, to);
  const says = (drawn: boolean) =>
    far && line({ map: "FakeHill_Child", child: true, drawn }, from, to, far);
  const ends =
    "FakeHill_Child, child, from 0.00, 1.00, 0.00 to 3.00, -3.00, 0.00";
  const how = "3.00 m flat, 4.00 m down, 5.00 m straight";
  expect(says(false)).toBe(`${ends}: ${how}`);
  // One off the 3D map has its heights, and still wasn't read from the game.
  expect(says(true)).toBe(`${ends}, drawn on the map: ${how}`);
});
