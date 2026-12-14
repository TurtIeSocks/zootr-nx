import { expect, test } from "vitest";
import { fanOut } from "@/features/map-view/fan";

const at = (hash: string, x: number, z: number, r = 1) => ({
  hash,
  x,
  z,
  r,
});
const gap = ([ax, az]: [number, number], [bx, bz]: [number, number]) =>
  Math.hypot(ax - bx, az - bz);

test("a pin alone keeps its spot", () => {
  const spots = fanOut([at("1", 5, 5), at("2", 9, 5)]);
  expect(spots.get("1")).toEqual([5, 5]);
  expect(spots.get("2")).toEqual([9, 5]);
});

test("pins on one spot spread round it, touching but not covering", () => {
  const spots = fanOut([at("2", 5, 5), at("1", 5, 5)]);
  const [a, b] = [spots.get("1"), spots.get("2")];
  if (!a || !b) throw new Error("both pinned");
  expect(gap(a, b)).toBeCloseTo(2);
  expect((a[0] + b[0]) / 2).toBeCloseTo(5);
  expect((a[1] + b[1]) / 2).toBeCloseTo(5);
});

test("three on one spot make a ring, the same ring whatever their order", () => {
  const pins = [at("1", 0, 0), at("2", 0.3, 0), at("3", 0, 0.3)];
  const spots = fanOut(pins);
  const again = fanOut([...pins].reverse());
  const ring = ["1", "2", "3"].map(
    (h): [number, number] => spots.get(h) ?? [0, 0],
  );
  for (const [i, p] of ring.entries()) {
    expect(gap(p, ring[(i + 1) % 3] ?? p)).toBeCloseTo(2);
    expect(again.get(`${i + 1}`)).toEqual(p);
  }
});

test("pins that only overlap a little stay where they are", () => {
  const spots = fanOut([at("1", 0, 0), at("2", 1.5, 0)]);
  expect(spots.get("2")).toEqual([1.5, 0]);
});

test("marks of different sizes stack by the mean of their radii, ringed by the largest", () => {
  const spots = fanOut([at("1", 0, 0, 1), at("2", 1.2, 0, 2)]);
  const [a, b] = [spots.get("1"), spots.get("2")];
  if (!a || !b) throw new Error("both drawn");
  expect(gap(a, b)).toBeCloseTo(4);
  const apart = fanOut([at("1", 0, 0, 1), at("2", 1.6, 0, 2)]);
  expect(apart.get("2")).toEqual([1.6, 0]);
});
