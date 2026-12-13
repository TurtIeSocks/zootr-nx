import { act, renderHook } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import {
  addCard,
  checkCard,
  dropTargetsDraft,
  removeCard,
  useCardFindings,
  useCardKeys,
} from "@/features/targets/targets-cards";
import { full } from "@/lib/config";
import { useConfig } from "@/stores/config";

afterEach(() => {
  dropTargetsDraft();
  vi.resetModules();
});

test("a Check that finishes after its card went leaves nothing behind", () => {
  const keys = renderHook(() => useCardKeys());
  act(() => addCard());
  const key = keys.result.current[0] as string;
  const found = renderHook(() => useCardFindings(key));
  act(() => checkCard(key, [{ mark: "pass", text: "Fine" }]));
  expect(found.result.current).toEqual([{ mark: "pass", text: "Fine" }]);
  act(() => removeCard(key));
  act(() => checkCard(key, [{ mark: "warn", text: "Late" }]));
  expect(found.result.current).toBeUndefined();
  expect(keys.result.current).toEqual([]);
});

test("the cards start from the targets already saved when the store is made", async () => {
  vi.resetModules();
  const config = await import("@/stores/config");
  config.useConfig.setPath(
    "config",
    full({ targets: [{ name: "FakeOne", app: "/a", mod_dir: "/m" }] }),
  );
  const cards = await import("@/features/targets/targets-cards");
  const { result } = renderHook(() => cards.useCardKeys());
  expect(result.current).toHaveLength(1);
  expect(config.useConfig).not.toBe(useConfig);
});
