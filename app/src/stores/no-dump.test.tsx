import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { DUMP_GONE, NEED_DUMP } from "@/lib/config";
import { useConfig } from "@/stores/config";
import { useNoDump, useSeeds } from "@/stores/seeds";

afterEach(() => {
  cleanup();
  useSeeds.setPath("status", { game: false, targets: [] });
  useConfig.setPath("config.game", null);
});

/** Renders `useNoDump`, counting its draws. */
function watch() {
  const draws = { n: 0 };
  const view = renderHook(() => {
    draws.n++;
    return useNoDump();
  });
  return { draws, view };
}

test("says why there is no dump, and nothing once there is one", () => {
  const { view } = watch();
  expect(view.result.current).toBe(NEED_DUMP);
  act(() => useConfig.setPath("config.game", "/dump"));
  expect(view.result.current).toBe(DUMP_GONE);
  act(() => useSeeds.setPath("status", { game: true, targets: [] }));
  expect(view.result.current).toBe("");
});

test("a status poll that changes nothing here, or another config field, draws nothing", () => {
  const { draws } = watch();
  const before = draws.n;
  act(() => useSeeds.setPath("status", { game: false, targets: [] }));
  act(() => useConfig.setPath("config.color_recents", ["#ffffff"]));
  expect(draws.n - before).toBe(0);
});
