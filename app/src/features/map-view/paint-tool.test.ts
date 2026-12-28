import { afterEach, expect, test } from "vitest";
import type { PaintMoments } from "@/stores/moments-pages";
import {
  askSave,
  beginPaint,
  closePaint,
  nearestOf,
  openPaint,
  paintChanged,
  paintNow,
  pickPaint,
  reopenPaint,
  setBase,
  setPaint,
  undoPaint,
  without,
  withSquares,
} from "./paint-tool";

const square = (x: number, y: number, z: number) => [x, y, z, y, y, y, y];
const body = (...squares: number[][]) => new Float32Array(squares.flat());

afterEach(closePaint);

test("a square painted twice is one, and one on the floor above is left out", () => {
  const { painted, left } = withSquares(
    new Map(),
    body(square(1, 0, 1), square(1, 4, 1), square(2, 0, 1)),
  );
  expect([...painted.values()].map((s) => s[1])).toEqual([0, 0]);
  expect(left).toBe(1);
  const again = withSquares(painted, body(square(1, 0, 1)));
  expect(again).toEqual({ painted, left: 0 });
  expect(again.painted).toBe(painted);
});

test("the eraser leaves the floor above alone", () => {
  const all = body(square(1, 0, 1), square(1.5, 4, 1), square(9, 0, 1));
  const { painted } = withSquares(new Map(), all);
  const left = without(painted, [0, 0, 1], [2, 0, 1], 0.5);
  expect([...left.keys()]).toEqual(["1.5 1", "9 1"]);
});

test("an undo takes back the last stroke, not one that painted nothing", () => {
  openPaint("brush");
  beginPaint();
  setPaint(withSquares(new Map(), body(square(1, 0, 1))));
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
  const { painted } = withSquares(new Map(), body(square(1, 0, 1)));
  setPaint({ painted, size: 4 });
  openPaint("eraser");
  expect(paintNow()).toMatchObject({ tool: "eraser", size: 4 });
  expect(paintNow()?.painted).toBe(painted);
});

test("a zone's paint is something to save once it differs from its ground", () => {
  const zone = { map: "FakeKeep", room: 2, part: "b", label: "Fake Zone" };
  openPaint("brush");
  setPaint({ zone });
  const early = body(square(5, 0, 5));
  setPaint({ painted: withSquares(new Map(), early).painted });
  const changed = () => paintChanged(paintNow() as PaintMoments);
  expect(changed()).toBe(false);
  setBase(zone, body(square(1, 0, 1)));
  expect(paintNow()?.painted.size).toBe(2);
  expect(changed()).toBe(true);
  undoPaint();
  expect(paintNow()?.painted.size).toBe(1);
  expect(changed()).toBe(false);
  askSave();
  expect(paintNow()?.saving).toBeUndefined();
});

test("Close gaps starts over, whatever was painted", () => {
  openPaint("brush");
  setPaint(withSquares(new Map(), body(square(1, 0, 1))));
  openPaint("gaps");
  expect(paintNow()).toMatchObject({ tool: "gaps", painted: new Map() });
});

test("what's picked on the card is there when a tool is next taken out", () => {
  openPaint("auto");
  pickPaint({ least: 4, full: false });
  closePaint();
  openPaint("gaps");
  pickPaint({ wide: 6 });
  closePaint();
  openPaint("brush");
  expect(paintNow()).toMatchObject({ least: 4, full: false, wide: 6 });
  const { size, painted } = paintNow() as PaintMoments;
  expect([size, painted.size]).toEqual([2, 0]);
});

test("an undone save comes back with the card as it's set now", () => {
  openPaint("brush");
  const saved = paintNow() as PaintMoments;
  pickPaint({ size: 5 });
  closePaint();
  reopenPaint(saved);
  expect(paintNow()).toMatchObject({ size: 5, undone: true });
});
