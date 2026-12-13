import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { NewRunDialog } from "@/features/runs/new-run-dialog";
import { useConfig } from "@/stores/config";
import { useRuns } from "@/stores/runs";
import { runRow, toggleDef } from "@/test/fixtures";

/** How often the source picker read the runs' drafts: it does once per
 * draw, so this counts its draws, which typing in Name must not cause. */
const reads = vi.hoisted(() => ({ calls: 0 }));
vi.mock("@/stores/draft", async (original) => {
  const real = await original<typeof import("@/stores/draft")>();
  const useRunDrafts = Object.assign(
    ((select: Parameters<typeof real.useRunDrafts>[0]) => {
      reads.calls++;
      return real.useRunDrafts(select);
    }) as typeof real.useRunDrafts,
    real.useRunDrafts,
  );
  return { ...real, useRunDrafts };
});

afterEach(cleanup);

test("typing in Name does not draw the source picker again", () => {
  useConfig.setPath("config.targets", [
    { name: "Emu", app: "/a", mod_dir: "/m" },
  ]);
  useConfig.setPath("config.picked", null);
  useConfig.setPath("config.favorites", []);
  useConfig.setPath("schema", [toggleDef("a")]);
  useRuns.setState({
    rows: [
      runRow({ id: "r1", name: "One" }),
      runRow({ id: "r2", name: "Two" }),
    ],
    loaded: true,
  });
  render(<NewRunDialog open onClose={() => {}} />);
  const name = screen.getByRole("textbox", { name: "Name" });
  const before = reads.calls;
  for (const text of ["P", "Pl", "Pla", "Play"]) {
    fireEvent.change(name, { target: { value: text } });
  }
  expect(reads.calls - before).toBe(0);
  expect((name as HTMLInputElement).value).toBe("Play");
});
