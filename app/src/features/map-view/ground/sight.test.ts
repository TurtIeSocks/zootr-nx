import { expect, test } from "vitest";
import type { Box } from "@/lib/map/levels";
import {
  about,
  dragged,
  eye,
  northUp,
  type Point,
  turned,
  under,
  whole,
  zoomed,
} from "./sight";

const FRAME: Box = [100, 200, 80, 40];
const home = whole(FRAME, 10, 1.5);

const near = (a: Point | null, b: Point) => {
  expect(a).not.toBeNull();
  b.forEach((v, i) => {
    expect(a?.[i]).toBeCloseTo(v, 4);
  });
};

test("a map opens on its middle, tilted, north up and whole", () => {
  near(home.at, [140, 10, 220]);
  near(under(home, [0, 0], 1.5, 10), home.at);
  expect(eye(home)[1]).toBeGreaterThan(10);
  expect(eye(home)[2]).toBeGreaterThan(220);
  const flat = northUp(home);
  for (const [x, z] of [
    [100, 200],
    [180, 240],
  ] as const) {
    const corner = under(flat, [x < 140 ? -1 : 1, z < 220 ? 1 : -1], 1.5, 10);
    expect(Math.abs((corner?.[0] ?? 0) - 140)).toBeGreaterThanOrEqual(39.9);
    expect(Math.abs((corner?.[2] ?? 0) - 220)).toBeGreaterThanOrEqual(19.9);
  }
});

test("a drag keeps the ground it took under the cursor", () => {
  const s = turned(home, 0.7, 0.2);
  const held = under(s, [0.3, -0.2], 1.5, 12) as Point;
  near(under(dragged(s, held, [-0.4, 0.1], 1.5), [-0.4, 0.1], 1.5, 12), held);
});

test("a drag past the horizon moves nothing", () => {
  const low = turned(home, 0, 2);
  expect(under(low, [0, 1], 1.5, 10)).toBeNull();
  expect(dragged(low, home.at, [0, 1], 1.5)).toBe(low);
});

test("a zoom keeps what's under the cursor there, and stops both ways", () => {
  const held = under(home, [0.5, 0.4], 1.5, 10) as Point;
  const closer = zoomed(home, held, 0.5, home);
  expect(closer.far).toBeCloseTo(home.far / 2);
  near(under(closer, [0.5, 0.4], 1.5, 10), held);
  let [s, t] = [home, home];
  for (let i = 0; i < 60; i++) {
    s = zoomed(s, home.at, 0.5, home);
    t = zoomed(t, home.at, 1.5, home);
  }
  expect(s.far).toBeCloseTo(2);
  expect(t.far).toBeLessThanOrEqual(home.far * 3);
});

test("it leans from straight down to near the ground and no further", () => {
  expect(turned(home, 0, -9).tilt).toBe(0);
  expect(turned(home, 0, 9).tilt).toBeLessThan(Math.PI / 2);
  expect(northUp(turned(home, 2, 0.3))).toMatchObject({ yaw: 0, tilt: 0 });
});

test("a turn is about the ground in the middle, with no jump", () => {
  const at = under(home, [0, 0], 1.5, 4) as Point;
  const s = about(home, at);
  near(eye(s), eye(home));
  near(under(turned(s, 1, 0), [0, 0], 1.5, 4), at);
});
