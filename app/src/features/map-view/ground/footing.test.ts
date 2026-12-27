import { expect, test } from "vitest";
import { standBy } from "./footing";

const face = { at: [10, 5, 10] as [number, number, number], slope: 80 };

test("a click on a steep face goes to the nearest ground as high as it", () => {
  const seen = new Float32Array(
    [
      [0, 0, 0, 0], // Nothing there.
      [10, 5, 10, 80], // The face.
      [10.2, 3, 10, 0], // The ground under it, too low.
      [12, 5.4, 10, 10],
      [11, 5.4, 10, 10],
      [14, 5, 10, 0], // Too far.
    ].flat(),
  );
  expect(standBy(seen, face, 45)?.at).toEqual([11, expect.closeTo(5.4), 10]);
  expect(standBy(seen.subarray(0, 12), face, 45)).toBeNull();
});
