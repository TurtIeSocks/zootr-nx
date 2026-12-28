import { expect, test } from "vitest";
import type { MapGround, MapSkins } from "@/bindings";
import {
  bandOf,
  runs,
  runsThere,
  shownWaters,
  split,
  splitSkins,
  within,
} from "./mesh";

const piece = (triangles: number, unseen = false) => ({
  triangles,
  unseen,
  trees: false,
});

const HEAD = {
  points: 3,
  pieces: [piece(1), piece(2), piece(1, true), piece(1)],
  waters: [
    { triangles: 1, deep: 9 },
    { triangles: 1, deep: 2 },
  ],
} as MapGround;

/** Its second piece isn't there. */
const THERE = [true, false, true, true];

const body = () => {
  const bytes = new ArrayBuffer((9 + 15 + 18) * 4);
  new Float32Array(bytes, 0, 9).set([1, 2, 3], 6);
  new Uint32Array(bytes, 36, 15).set([0, 1, 2]);
  new Float32Array(bytes, 96, 18).fill(7, 9);
  return bytes;
};

test("a ground's file is its points, then its corners, then its waters", () => {
  const { points, corners, waters } = split(HEAD, body());
  expect([...points.slice(6)]).toEqual([1, 2, 3]);
  expect([...corners.slice(0, 3)]).toEqual([0, 1, 2]);
  expect([...waters.slice(8, 10)]).toEqual([0, 7]);
});

test("a file cut short is refused", () => {
  expect(() => split(HEAD, body().slice(4))).toThrow("cut short");
});

test("a hidden piece leaves its corners out, and invisible walls are their own", () => {
  expect(runs(HEAD.pieces, THERE, (p) => !p.unseen)).toEqual([
    { start: 0, count: 3 },
    { start: 12, count: 3 },
  ]);
  expect(runs(HEAD.pieces, THERE, (p) => p.unseen)).toEqual([
    { start: 9, count: 3 },
  ]);
});

test("only shown water is drawn, with its own depth", () => {
  const { waters } = split(HEAD, body());
  const { points, deep } = shownWaters(HEAD, waters, [null, 0]);
  expect([...points]).toEqual(Array(9).fill(7));
  expect([...deep]).toEqual([2, 2, 2]);
});

test("a raised water is as much deeper, and stays where it was in the file", () => {
  const { waters } = split(HEAD, body());
  const { points, deep } = shownWaters(HEAD, waters, [null, 3]);
  expect([...points]).toEqual([7, 10, 7, 7, 10, 7, 7, 10, 7]);
  expect([...deep]).toEqual([5, 5, 5]);
  expect([...waters.slice(9)]).toEqual(Array(9).fill(7));
});

test("a floor picked goes from the one under it to its own top", () => {
  const floors = [
    { label: "B1", top: 4, still: false },
    { label: "1F", top: 9, still: false },
    { label: "2F", top: null, still: false },
  ];
  expect(bandOf(floors, "B1")).toEqual({
    at: 0,
    low: undefined,
    high: 4,
  });
  expect(bandOf(floors, "1F")).toEqual({ at: 1, low: 4, high: 9 });
  expect(bandOf(floors, "2F")).toEqual({
    at: 2,
    low: 9,
    high: undefined,
  });
  const whole = { at: -1, low: undefined, high: undefined };
  expect(bandOf(floors, null)).toEqual(whole);
  expect(bandOf([], "1F")).toEqual(whole);
});

test("a cut picked on another floor hides nothing of this one", () => {
  const band = { low: 4, high: 9 };
  expect([3, 6, 12].map((y) => within(band, y))).toEqual([
    undefined,
    6,
    undefined,
  ]);
  expect(within({ low: undefined, high: undefined }, 12)).toBe(12);
  expect(within(band, undefined)).toBeUndefined();
});

const SKINS = {
  points: 3,
  pictures: 2,
  side: 1,
  skins: [{ piece: 1, from: 0, triangles: 1 }],
} as MapSkins;

test("the walls' file is points, places, corners, paints and pictures", () => {
  const bytes = new ArrayBuffer(3 * 22 + 12 + 8);
  new Float32Array(bytes, 0, 15).set([1, 2, 3, 4, 5, 6, 7, 8, 9, 0.5, 0.25]);
  new Uint32Array(bytes, 60, 3).set([2, 1, 0]);
  new Uint16Array(bytes, 72, 3).set([0, 0, 1]);
  new Uint8Array(bytes, 78).fill(9);
  const got = splitSkins(SKINS, bytes);
  expect([...got.points.slice(6)]).toEqual([7, 8, 9]);
  expect([...got.uvs.slice(0, 2)]).toEqual([0.5, 0.25]);
  expect([...got.corners]).toEqual([2, 1, 0]);
  expect([...got.paints]).toEqual([0, 0, 1]);
  expect([...got.pictures]).toEqual(Array(8).fill(9));
  expect(() => splitSkins(SKINS, bytes.slice(4))).toThrow("cut short");
});

test("what a hidden piece looks like is hidden with it", () => {
  const parts = [
    { piece: 0, from: 0, triangles: 2 },
    { piece: 1, from: 2, triangles: 1 },
    { piece: 2, from: 3, triangles: 4 },
  ];
  expect(runsThere(parts, THERE)).toEqual([
    { start: 0, count: 6 },
    { start: 9, count: 12 },
  ]);
});
