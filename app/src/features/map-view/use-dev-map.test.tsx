import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { useChecks } from "@/stores/checks";
import { useConfig } from "@/stores/config";
import { useUi } from "@/stores/ui";

const logic = vi.hoisted(() => ({ fail: false }));
vi.mock("@/bindings", () => ({
  commands: {
    plandoPins: async () => ({
      status: "ok",
      data: {
        spots: [],
        pins: [
          { hash: "1", map: "FakeField_Child", at: [1, 0, 1], floor: null },
        ],
      },
    }),
    devMapParts: async () => ({ status: "ok", data: [] }),
    devShortcuts: async () => ({ status: "ok", data: [] }),
    devLogicWatch: async () => {},
    devLogic: async () =>
      logic.fail
        ? { status: "error", error: "broken" }
        : {
            status: "ok",
            data: { disk: true, error: null, rules: {}, version: 1 },
          },
  },
  events: { devLogicChanged: { listen: async () => () => {} } },
}));

import { state } from "@/features/map-view/fixture";
import { useDevMap } from "@/features/map-view/use-dev-map";

afterEach(cleanup);

const settle = () =>
  act(async () => {
    await new Promise((r) => setTimeout(r, 50));
  });

test("a logic error appearing says why and keeps the drawn map as it was", async () => {
  useConfig.setPath("config.dev_tools", true);
  useUi.setPath("mapDev", true);
  useChecks.setState({ rows: [], doors: [] });
  const seeded = state();
  const { result } = renderHook(() => useDevMap(seeded));
  await settle();
  const before = result.current;
  expect(before.error).toBeUndefined();
  logic.fail = true;
  await act(async () => {
    window.dispatchEvent(new Event("focus"));
  });
  await settle();
  const after = result.current;
  expect(after.error).toBeDefined();
  expect(after.state).toBe(before.state);
  expect(after.all).toBe(before.all);
  expect(after.doors).toBe(before.doors);
  expect(after.view).toBe(before.view);
});
