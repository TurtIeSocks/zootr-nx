import { cleanup, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { schema as defs, installed, show } from "@/test/settings-view";

const NOTE = "Defaults for new playthroughs. Runs you've made keep their own.";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const PAGES = ["General", "plando", "colors", "audio"];

test("each Global page says it sets the defaults for new playthroughs", () => {
  for (const section of PAGES) {
    show({ defs, section });
    expect(screen.getByText(NOTE)).toBeTruthy();
    cleanup();
  }
});

test("a run's pages don't", () => {
  for (const section of PAGES) {
    show({ defs, section, seed: installed({}), state: "ready" });
    expect(screen.queryByText(NOTE)).toBeNull();
    cleanup();
  }
});

test("the app's own pages don't", () => {
  show({ defs, section: "settings" });
  expect(screen.queryByText(NOTE)).toBeNull();
});
