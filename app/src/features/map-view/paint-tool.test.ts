import { afterEach, expect, test } from "vitest";
import {
  beginPaint,
  closePaint,
  nearestOf,
  openPaint,
  paintNow,
  setPaint,
  undoPaint,
  without,
  withSquares,
} from "./paint-tool";

const square = (x: number, y: number, z: number) => [x, y, z, y, y, y, y];
const body = (...squares: number[][]) => new Float32Array(squares.flat());

afterEach(closePaint);

test("a square painted twice is one, and one on the floor above is another", () => {
  const once = withSquares(new Map(), body(square(1, 0, 1), square(1, 4, 1)));
  expect(once.size).toBe(2);
  expect(withSquares(once, body(square(1, 0, 1)))).toBe(once);
});

test("the eraser leaves the floor above alone", () => {
  const all = body(square(1, 0, 1), square(1, 4, 1), square(9, 0, 1));
  const left = without(withSquares(new Map(), all), [0, 0, 1], [2, 0, 1], 0.5);
  expect([...left.keys()]).toEqual(["1 4 1", "9 0 1"]);
});

test("an undo takes back the last stroke, not one that painted nothing", () => {
  openPaint("brush");
  beginPaint();
  setPaint({ painted: withSquares(new Map(), body(square(1, 0, 1))) });
  beginPaint();
  undoPaint();
  expect(paintNow()?.painted.size).toBe(0);
});

test("a stroke goes on from its square nearest the pointer", () => {
  const all = body(square(1, 0, 1), square(3, 1, 1));
  expect(nearestOf(all, [9, 50, 1])).toEqual([3, 1, 1]);
  expect(nearestOf(body(), [9, 50, 1])).toBeNull();
});

test("another tool taken out keeps what's painted", () => {
  openPaint("brush");
  const painted = withSquares(new Map(), body(square(1, 0, 1)));
  setPaint({ painted, size: 4 });
  openPaint("eraser");
  expect(paintNow()).toMatchObject({ tool: "eraser", size: 4 });
  expect(paintNow()?.painted).toBe(painted);
});
