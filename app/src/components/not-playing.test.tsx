import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import type { TargetStatus } from "@/bindings";
import { WhilePlaying } from "@/components/not-playing";
import { useRoute } from "@/stores/route";
import { useRuns } from "@/stores/runs";
import { useSeeds } from "@/stores/seeds";
import { runRow } from "@/test/fixtures";

const row = runRow({ target: "Emu" }, { state: "started" });
const target: TargetStatus = {
  name: "Emu",
  app: true,
  mod_dir: true,
  running: true,
};

afterEach(() => {
  cleanup();
  useRoute.setPath("run", null);
  useSeeds.setPath("status", { game: true, targets: [] });
});

/** Shows a live view in `run`, its target's status `status`. */
function show(run: string | null, status: Partial<TargetStatus>[]) {
  useRuns.setState({ loaded: true, rows: [row] });
  useRoute.setPath("run", run);
  useSeeds.setPath("status", {
    game: true,
    targets: status.map((s) => ({ ...target, ...s })),
  });
  render(
    <WhilePlaying>
      <p>The live view</p>
    </WhilePlaying>,
  );
}

test("a run that isn't playing asks to be played, though another run plays", () => {
  show(row.run.id, [{ run: "other-run" }]);
  expect(screen.getByText("Play this run to see it live.")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Go to Play" })).toBeTruthy();
  expect(screen.queryByText("The live view")).toBeNull();
});

test("the run playing shows the view, and asks again once its game quits", () => {
  show(row.run.id, [{ run: row.run.id }]);
  expect(screen.getByText("The live view")).toBeTruthy();
  act(() =>
    useSeeds.setPath("status.targets", [
      { ...target, running: false, run: row.run.id },
    ]),
  );
  expect(screen.getByText("Play this run to see it live.")).toBeTruthy();
});

test("outside a run the view shows as it is", () => {
  show(null, []);
  expect(screen.getByText("The live view")).toBeTruthy();
});
