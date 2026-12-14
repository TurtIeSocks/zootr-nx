import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { Save } from "@/routes/save/save";
import { useRoute } from "@/stores/route";
import { useUi } from "@/stores/ui";

const ok = <T,>(data: T) => Promise.resolve({ status: "ok" as const, data });

vi.mock("@/bindings", () => ({
  commands: {
    saveSlots: () =>
      ok([
        {
          slot: 0,
          stamp: 1,
          continues: false,
          child: true,
          stones: [],
          medallions: [],
          stats: [],
          error: null,
        },
      ]),
    savePresets: () => Promise.resolve([]),
  },
}));

/** How often the page's frame drew: the slots load, the run it follows
 * and the slot's tabs all change under it, and it should stay still. */
const drawn = vi.hoisted(() => ({ frames: 0 }));
vi.mock("@/components/page-header", async (original) => {
  const real = await original<typeof import("@/components/page-header")>();
  return {
    ...real,
    PageHeader: (props: React.ComponentProps<typeof real.PageHeader>) => {
      drawn.frames++;
      return real.PageHeader(props);
    },
  };
});

afterEach(() => {
  cleanup();
  useRoute.setPath("run", null);
});

test("the slots loading again for another run does not draw the page's header", async () => {
  useUi.setPath("save.tab", "presets");
  render(<Save />);
  await screen.findByRole("radiogroup", { name: "Slot" });
  const before = drawn.frames;
  expect(before).toBeGreaterThan(0);
  await act(async () => useRoute.setPath("run", "other-run"));
  await screen.findByRole("radiogroup", { name: "Slot" });
  expect(drawn.frames - before).toBe(0);
});

/** How often the tab strip drew: what's pending feeds the views' reads
 * beneath it, and the strip should stay still. */
const strip = vi.hoisted(() => ({ draws: 0 }));
vi.mock("@/components/ui/segmented", async (original) => {
  const real = await original<typeof import("@/components/ui/segmented")>();
  return {
    ...real,
    Segmented: (props: React.ComponentProps<typeof real.Segmented>) => {
      if (props["aria-label"] === "View") strip.draws++;
      return real.Segmented(props);
    },
  };
});

test("a change to the pending presets or edits does not draw the tab strip", async () => {
  useUi.setPath("save.tab", "presets");
  useUi.setPath("save.slot", 0);
  render(<Save />);
  await screen.findByRole("button", { name: "Presets" });
  const before = strip.draws;
  expect(before).toBeGreaterThan(0);
  await act(async () => useUi.setPath("save.presets", ["Fake Preset"]));
  await act(async () => useUi.setPath("save.edits", []));
  expect(strip.draws - before).toBe(0);
  useUi.setPath("save.presets", []);
});
