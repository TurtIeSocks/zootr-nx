import { expect, test } from "vitest";
import { covers } from "./drapes";

test("a spot lies on a shape by where it is and how high", () => {
  // A slope up from x 0 to 4, half of a square.
  const triangles = new Float32Array([0, 10, 0, 0, 10, 4, 4, 14, 4]);
  const slope = { triangles, borders: [], box: [0, 0, 4, 4] as const };
  const on = (at: [number, number, number]) =>
    covers({ ...slope, box: [...slope.box] }, at);
  expect(on([1, 11, 3])).toBe(true);
  expect(on([1, 11.2, 3])).toBe(true);
  // Under it, in the square's other half, and past it.
  expect(on([1, 9, 3])).toBe(false);
  expect(on([3, 13, 1])).toBe(false);
  expect(on([9, 13, 3])).toBe(false);
});
