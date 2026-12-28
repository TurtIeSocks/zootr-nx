import { expect, test, vi } from "vitest";
import { commands, type MapShape, type MapShown } from "@/bindings";
import { useShell } from "@/stores/shell";
import { covers, drape } from "./drapes";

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

test("a shape is laid out once for its ground, the map saying so, and again after a failure", async () => {
  const shape = (y: number): MapShape => ({ rings: [], on: { near: y } });
  const shown = (child: boolean) => ({ child }) as MapShown;
  const laid = vi
    .spyOn(commands, "mapDrape")
    .mockImplementation(async (_area, _shown, shapes) => ({
      status: "ok",
      data: {
        path: "",
        shapes: shapes.map(() => ({ triangles: 1, borders: [] })),
      },
    }));
  const asked = () => {
    const calls = laid.mock.calls.map(([, , s]) => s.map((x) => x.on));
    laid.mockClear();
    return calls;
  };
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => new Response(new Float32Array(18))),
  );

  const both = [
    drape("Zora River", shown(true), [shape(1), shape(2)]),
    drape("Zora River", shown(true), [shape(2), shape(3)]),
  ];
  expect(useShell.getState().pages?.working?.[0]?.what).toBe(
    "Drawing the zones",
  );
  const [first, second] = await Promise.all(both);
  expect(first).toHaveLength(2);
  expect(second?.[0]).toBe(first?.[1]);
  expect(asked()).toEqual([[{ near: 1 }, { near: 2 }], [{ near: 3 }]]);
  expect(useShell.getState().pages?.working).toEqual([]);

  await drape("Zora River", shown(true), [shape(1)]);
  expect(asked()).toEqual([]);
  await drape("Zora River", shown(false), [shape(1)]);
  expect(asked()).toEqual([[{ near: 1 }]]);

  laid.mockResolvedValueOnce({ status: "error", error: "no ground" });
  await expect(drape("Zora River", shown(false), [shape(4)])).rejects.toThrow(
    "no ground",
  );
  await drape("Zora River", shown(false), [shape(4)]);
  expect(asked()).toEqual([[{ near: 4 }], [{ near: 4 }]]);
  vi.unstubAllGlobals();
});
