import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { NewRunDialog } from "@/features/runs/new-run-dialog";
import { useConfig } from "@/stores/config";
import { useRuns } from "@/stores/runs";
import { runRow, toggleDef } from "@/test/fixtures";

/** How often the source picker priced a source's changes: its work per
 * render, which typing in the name must not repeat. */
const priced = vi.hoisted(() => ({ calls: 0 }));
vi.mock("@/features/runs/source-counts", async (original) => {
  const real = await original<typeof import("@/features/runs/source-counts")>();
  return {
    ...real,
    changesFromBase: (...args: Parameters<typeof real.changesFromBase>) => {
      priced.calls++;
      return real.changesFromBase(...args);
    },
  };
});

afterEach(cleanup);

test("typing in Name does not price the sources again", () => {
  useConfig.setPath("config.targets", [
    { name: "Emu", app: "/a", mod_dir: "/m" },
  ]);
  useConfig.setPath("config.picked", null);
  useConfig.setPath("config.favorites", []);
  useConfig.setPath("config.settings", { a: true });
  useConfig.setPath("schema", [toggleDef("a"), toggleDef("b")]);
  useRuns.setState({
    rows: [
      runRow({ id: "r1", name: "One" }),
      runRow({ id: "r2", name: "Two" }),
    ],
    loaded: true,
  });
  render(<NewRunDialog open onClose={() => {}} />);
  const name = screen.getByRole("textbox", { name: "Name" });
  const before = priced.calls;
  for (const text of ["P", "Pl", "Pla", "Play"]) {
    fireEvent.change(name, { target: { value: text } });
  }
  expect(priced.calls - before).toBe(0);
  expect((name as HTMLInputElement).value).toBe("Play");
});
