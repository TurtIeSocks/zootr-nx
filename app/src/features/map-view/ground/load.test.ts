import { expect, test, vi } from "vitest";
import { commands, type MapGround } from "@/bindings";
import { useShell } from "@/stores/shell";
import { loadGround } from "./load";

test("the map says the ground's being read till it's there", async () => {
  const head = { path: "", points: 0, pieces: [], waters: [], plans: null };
  vi.spyOn(commands, "mapGround").mockResolvedValue({
    status: "ok",
    data: head as unknown as MapGround,
  });
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => new Response(new ArrayBuffer(0))),
  );
  const working = () => useShell.getState().pages?.working?.map((w) => w.what);

  const read = loadGround("0FakeLand");
  expect(working()).toEqual(["Reading the ground"]);
  expect((await read).key).toBe("0FakeLand");
  expect(working()).toEqual([]);
  vi.unstubAllGlobals();
});
