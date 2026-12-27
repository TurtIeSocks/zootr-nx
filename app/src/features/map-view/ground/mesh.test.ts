import { expect, test } from "vitest";
import type { MapGround } from "@/bindings";
import { runs, shownWaters, split } from "./mesh";

const piece = (triangles: number, unseen = false) => ({ triangles, unseen });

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
  expect(runs(HEAD.pieces, THERE, false)).toEqual([
    { start: 0, count: 3 },
    { start: 12, count: 3 },
  ]);
  expect(runs(HEAD.pieces, THERE, true)).toEqual([{ start: 9, count: 3 }]);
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
