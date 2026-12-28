import { beforeEach, expect, test, vi } from "vitest";
import type { MapState } from "@/bindings";

const mapState = vi.hoisted(() => vi.fn());

vi.mock("@/bindings", () => ({ commands: { mapState }, events: {} }));

import { load, useMap } from "@/stores/map";

/** A new copy each time, as the backend sends it. */
const answer = (refilled: boolean) => () =>
  Promise.resolve({
    status: "ok",
    data: { id: 7, areas: [{ name: "FakeField" }], refilled },
  });

const read = async (refilled: boolean): Promise<MapState | null> => {
  mapState.mockImplementationOnce(answer(refilled));
  await load();
  return useMap.getState().state;
};

beforeEach(() => useMap.setState({ loaded: false, state: null }));

test("a map read again that says the same is the one it was", async () => {
  const first = await read(false);
  expect(first).not.toBeNull();
  expect(await read(false)).toBe(first);
});

test("a map that changed keeps the parts that didn't", async () => {
  const first = await read(false);
  const next = await read(true);
  expect(next?.refilled).toBe(true);
  expect(next?.areas).toBe(first?.areas);
});
