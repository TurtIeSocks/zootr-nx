import { expect, test } from "vitest";
import type { Box, Point } from "@/lib/map/levels";
import {
  about,
  dragged,
  eye,
  facing,
  glided,
  northUp,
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

test("the top of the picture is the way the game's camera looks", () => {
  // Its yaw looks toward (sin, cos) in (x, z).
  for (const yaw of [0, Math.PI / 2, Math.PI, -Math.PI / 2]) {
    const s = facing(home, home.at, yaw, -0.4);
    const ahead = under(s, [0, 0.3], 1.5, home.at[1]) as Point;
    const off = Math.hypot(ahead[0] - home.at[0], ahead[2] - home.at[2]);
    expect((ahead[0] - home.at[0]) / off).toBeCloseTo(Math.sin(yaw), 4);
    expect((ahead[2] - home.at[2]) / off).toBeCloseTo(Math.cos(yaw), 4);
    expect(s.tilt).toBeCloseTo(Math.PI / 2 - 0.4);
  }
  expect(facing(home, home.at, 1).tilt).toBe(home.tilt);
  expect(facing(home, home.at, 1, 0.5).tilt).toBeLessThan(Math.PI / 2);
});

test("a glide turns the short way round, keeps the zoom and gets there", () => {
  const deg = Math.PI / 180;
  const from = { ...home, yaw: 170 * deg };
  const to = { ...home, far: 5, yaw: -170 * deg };
  const half = glided(from, to, 0.5);
  expect(half.yaw / deg).toBeCloseTo(180, 4);
  expect(half.far).toBe(home.far);
  expect(glided(to, from, 0.5).yaw / deg).toBeCloseTo(-180, 4);
  // However many times round either has gone.
  expect(glided({ ...from, yaw: 890 * deg }, to, 0.5).yaw / deg).toBeCloseTo(
    900,
    4,
  );
  let s = from;
  for (let i = 0; i < 40; i++) s = glided(s, to, 0.5);
  expect(s).toEqual({ ...to, far: home.far });
});

test("a glide goes straight to what's out of the picture", () => {
  const [x, y, z] = home.at;
  const to = { ...home, at: [x + home.far * 2, y, z] as Point };
  expect(glided(home, to, 0.1).at).toEqual(to.at);
});
