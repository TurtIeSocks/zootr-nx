import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { Save } from "@/routes/save/save";
import { useUi } from "@/stores/ui";

vi.mock("@/bindings", () => ({
  commands: {
    saveSlots: () => Promise.resolve({ status: "ok", data: [] }),
    savePresets: () => Promise.resolve([]),
    saveItems: () => new Promise(() => {}),
  },
}));

/** How often the tabs' host drew: the mock calls the real component inside
 * its own, so a draw of the host is a draw of this one. */
const host = vi.hoisted(() => ({ draws: 0 }));
vi.mock("@/routes/save/slot-tabs", async (original) => {
  const real = await original<typeof import("@/routes/save/slot-tabs")>();
  return {
    ...real,
    SlotTabs: (props: Parameters<typeof real.SlotTabs>[0]) => {
      host.draws++;
      return real.SlotTabs(props);
    },
  };
});

afterEach(cleanup);

test("picking another tab draws the view and its picker, not the tabs' host", async () => {
  useUi.setPath("save.tab", "presets");
  useUi.setPath("save.slot", 0);
  render(<Save />);
  await screen.findByRole("button", { name: "Presets" });
  // The counter sees a draw at all.
  expect(host.draws).toBeGreaterThan(0);
  const before = host.draws;
  await act(async () => useUi.setPath("save.tab", "items"));
  expect(screen.getByRole("button", { name: "Inventory" })).toBeTruthy();
  expect(host.draws - before).toBe(0);
  useUi.setPath("save.slot", null);
});
