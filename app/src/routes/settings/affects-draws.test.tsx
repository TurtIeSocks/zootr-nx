import { act, cleanup, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { changeDraft } from "@/stores/draft";
import { installed, show } from "@/test/settings-view";

/** How often a row looked for the settings its picks force. */
const looked = vi.hoisted(() => ({ n: 0 }));
vi.mock("@/lib/settings", async (original) => {
  const real = await original<typeof import("@/lib/settings")>();
  return {
    ...real,
    affects: (...args: Parameters<typeof real.affects>) => {
      looked.n++;
      return real.affects(...args);
    },
  };
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("a row's drift changing does not look for what it affects again", async () => {
  show({ seed: installed({}), state: "ready" });
  const before = looked.n;
  await act(async () => {
    await changeDraft({ "open-forest": true });
  });
  expect(
    screen.getByRole("button", { name: "Reset Open forest" }),
  ).toBeTruthy();
  expect(looked.n).toBe(before);
});
