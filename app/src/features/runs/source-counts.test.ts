import { expect, test } from "vitest";
import { changesFromBase, draftSource } from "@/features/runs/source-counts";
import { fullDraft } from "@/stores/draft";

test("a source's season is one of its changes, and a run's draft keeps it", () => {
  expect(changesFromBase([], { settings: {} })).toBe(0);
  const source = draftSource(fullDraft({ season: "winter" }));
  expect(changesFromBase([], source)).toBe(1);
});

test("a source's Christmas lights are one of its changes", () => {
  const source = draftSource(fullDraft({ christmas_lights: true }));
  expect(changesFromBase([], source)).toBe(1);
});
