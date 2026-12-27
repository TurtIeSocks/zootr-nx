import { cleanup, renderHook } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { Here } from "@/bindings";
import type { PanelState } from "@/features/map-view/panel-store";
import { useBase, useTop } from "./use-ends";

const now = vi.hoisted(() => ({ mode: "following", y: 0, on: true }));

vi.mock("@/features/map-view/panel-store", () => ({
  usePanel: <T,>(pick: (s: PanelState) => T) =>
    pick({ mode: "off", here: { at: [0, now.y, 0] } as Here } as PanelState),
}));
vi.mock("@/features/map-view/use-follow", () => ({ useMode: () => now.mode }));
vi.mock("@/lib/map/follow", () => ({
  linkOn: () => (now.on ? [0, 0] : null),
}));

afterEach(() => {
  cleanup();
  Object.assign(now, { mode: "following", y: 0, on: true });
});

/** How low and how high a floor from 10 to 20 m goes, with Link at `y`. */
function ends(y: number, more: Partial<typeof now> = {}) {
  Object.assign(now, { y, ...more });
  const band = { at: 1, low: 10, high: 20 };
  const { result } = renderHook(() => [useBase(band), useTop(band)]);
  return result.current;
}

test("a floor stays as it is while Link is within it", () => {
  expect(ends(15)).toEqual([10, 20]);
});

test("a floor reaches Link where the game keeps him on it past its ends", () => {
  expect(ends(26.2)).toEqual([10, 29]);
  expect(ends(4.4)).toEqual([3, 20]);
});

test("nothing reaches for him off that floor, or with Follow off", () => {
  expect(ends(26, { on: false })).toEqual([10, 20]);
  expect(ends(26, { mode: "off", on: true })).toEqual([10, 20]);
});

test("the lowest and the highest floor have no end to stretch", () => {
  now.y = 99;
  const band = { at: 0, low: undefined, high: undefined };
  const { result } = renderHook(() => [useBase(band), useTop(band)]);
  expect(result.current).toEqual([undefined, undefined]);
});
