import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands, type StepEvent } from "@/bindings";
import { digits } from "@/features/generate/generate";
import { GenerateButton } from "@/routes/play/generate-button";
import { stepped, useSeeds } from "@/stores/seeds";
import { runRow } from "@/test/fixtures";

beforeEach(() => {
  mockIPC(() => {});
  vi.spyOn(commands, "runs").mockResolvedValue({ status: "ok", data: [] });
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearMocks();
  useSeeds.setState({
    blocked: "",
    busy: false,
    generating: false,
    stopping: false,
    steps: null,
  });
});

const row = runRow({ id: "fake-run" }, { state: "new" });

const button = (name: string | RegExp) =>
  screen.getByRole("button", { name }) as HTMLButtonElement;

/** Spies on the run's generate, answering an error so the run ends at
 * once. */
const spyGenerate = () =>
  vi
    .spyOn(commands, "runGenerate")
    .mockResolvedValue({ status: "error", error: "FakeStop" });

test("Generate builds the run's seed, a random one", async () => {
  const generate = spyGenerate();
  render(<GenerateButton row={row} />);
  fireEvent.click(button("Generate"));
  await waitFor(() =>
    expect(generate).toHaveBeenLastCalledWith(
      "fake-run",
      null,
      expect.anything(),
    ),
  );
});

test("a share code is no seed number: it has a dialog of its own", () => {
  expect(digits("ZR1-abc123")).toBe("");
  expect(digits("4 2x")).toBe("42");
});

test("a run with a seed already says Generate again, with no menu", () => {
  render(<GenerateButton row={row} again />);
  expect(button("Generate again")).toBeTruthy();
  expect(
    screen.queryByRole("button", { name: "More ways to generate" }),
  ).toBeNull();
});

test("a blocked Generate stays hoverable, says why, and generates nothing", () => {
  const generate = spyGenerate();
  useSeeds.setState({ blocked: "Close the game first" });
  render(<GenerateButton row={row} />);
  const go = button("Generate");
  expect(go.getAttribute("aria-disabled")).toBe("true");
  expect(go.disabled).toBe(false);
  fireEvent.click(go);
  expect(generate).not.toHaveBeenCalled();
});

test("an Archipelago run whose file wasn't kept can't generate", () => {
  const generate = spyGenerate();
  render(
    <GenerateButton
      row={runRow({ kind: { type: "ap", file: "" } }, { state: "new" })}
    />,
  );
  expect(button("Generate").getAttribute("aria-disabled")).toBe("true");
  fireEvent.click(button("Generate"));
  expect(generate).not.toHaveBeenCalled();
});

/** A run's job at its second step of seven. */
function working(run: string) {
  const events: StepEvent[] = [
    { kind: "began", step: "dump" },
    { kind: "ended", step: "dump", detail: "cached", secs: 0.4 },
    { kind: "began", step: "checks" },
  ];
  const steps = events.reduce(stepped, {
    rows: [],
    end: null,
    secs: 0,
    total: 7,
    of: { run },
  });
  useSeeds.setState({ generating: true, steps });
}

test("while its job runs it shows the step and count, and Stop stops it", () => {
  const stop = vi.spyOn(commands, "stopGenerate").mockResolvedValue();
  working("fake-run");
  render(<GenerateButton row={row} />);
  const job = button("Stop");
  expect(job.textContent).toContain("Reading checks…");
  expect(job.textContent).toContain("2 / 7");
  fireEvent.click(job);
  expect(stop).toHaveBeenCalledOnce();
  expect(button("Stopping").disabled).toBe(true);
});

test("another run's job leaves this run's button waiting, not stopping", () => {
  working("another-run");
  useSeeds.setState({ busy: true });
  render(<GenerateButton row={row} />);
  expect(screen.queryByRole("button", { name: "Stop" })).toBeNull();
  expect(button("Generate").disabled).toBe(true);
});
