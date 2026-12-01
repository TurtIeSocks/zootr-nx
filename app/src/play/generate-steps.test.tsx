import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { StepEvent } from "@/bindings";
import { GenerateSteps } from "@/play/generate-steps";
import { type Steps, stepped, useSeeds } from "@/stores/seeds";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  useSeeds.setPath("rebuilt", null);
  useSeeds.setPath("error", undefined);
  useSeeds.setPath("steps", null);
  useSeeds.setPath("generating", false);
  useSeeds.setPath("modNotes", []);
});

/** A run that read the dump and is reading checks. */
const events: StepEvent[] = [
  { kind: "began", step: "dump" },
  { kind: "detail", text: "cached" },
  { kind: "ended", step: "dump", detail: "cached", secs: 0.4 },
  { kind: "began", step: "checks" },
];
const running = events.reduce(stepped, { rows: [], end: null, secs: 0 });

/** Renders the step list for `steps`, while `generating` or after. */
function show(steps: Steps, generating: boolean) {
  useSeeds.setPath("steps", steps);
  useSeeds.setPath("generating", generating);
  render(<GenerateSteps />);
}

const label = (name: string) => screen.queryByLabelText(name);

test("a running step spins beside the finished ones", () => {
  show(running, true);
  expect(screen.getByText("Reading the dump")).toBeTruthy();
  expect(screen.getByText("cached")).toBeTruthy();
  expect(screen.getByText("0.4 s")).toBeTruthy();
  expect(screen.getByText("Reading checks")).toBeTruthy();
  expect(label("Running")).toBeTruthy();
  expect(screen.queryByText("Building logic")).toBeNull();
  expect(screen.queryByText("Copy Log")).toBeNull();
});

test("a finished run is one line until Details opens its steps", () => {
  show({ ...running, end: { kind: "done" }, secs: 5.3 }, false);
  expect(screen.getByText(/Generated in 5.3 s/)).toBeTruthy();
  expect(screen.queryByText("Reading the dump")).toBeNull();
  expect(screen.getByText("Copy Log")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Details" }));
  expect(screen.getByText("Reading the dump")).toBeTruthy();
});

test("a failed run marks the step it failed in", () => {
  const error = { kind: "failed", error: "broke" } as const;
  show({ ...running, end: error }, false);
  expect(label("Failed")).toBeTruthy();
  expect(label("Running")).toBeNull();
  expect(screen.getAllByRole("listitem")[1]?.textContent).not.toMatch(/ s$/);
  expect(screen.getByText("Copy Log")).toBeTruthy();
});

test("a failed step shows no time while the run's answer is still on its way", () => {
  const error = { kind: "failed", error: "broke" } as const;
  show({ ...running, end: error }, true);
  expect(label("Failed")).toBeTruthy();
  expect(label("Running")).toBeNull();
  expect(screen.getAllByRole("listitem")[1]?.textContent).not.toMatch(/ s$/);
});

test("a stopped run says what the targets hold", () => {
  const end = { kind: "stopped", took_off: false } as const;
  const stopped = "Stopped: the targets are as they were";
  show({ ...running, end, stopped }, false);
  expect(screen.getByText(stopped)).toBeTruthy();
  expect(screen.getByText("Copy Log")).toBeTruthy();
});

test("the step a run stopped in is marked stopped, with no time", () => {
  const end = { kind: "stopped", took_off: false } as const;
  show({ ...running, end }, false);
  const last = screen.getAllByRole("listitem")[1];
  expect(last?.querySelector('[aria-label="Stopped"]')).toBeTruthy();
  expect(label("Done")).toBeTruthy();
  expect(last?.textContent).not.toMatch(/ s$/);
});

test("a finished rebuild says so and has no log to copy", () => {
  useSeeds.setPath("rebuilt", "FakeBuild");
  const rows = [{ kind: "began", step: "rebuilding" }] as StepEvent[];
  const rebuilt = rows.reduce(stepped, { rows: [], end: null, secs: 0 });
  show({ ...rebuilt, end: { kind: "done" }, secs: 840 }, false);
  expect(screen.getByText(/Rebuilt in 840.0 s/)).toBeTruthy();
  expect(screen.queryByText("Copy Log")).toBeNull();
});

test("why a run failed shows under its steps", () => {
  const end = { kind: "failed", error: "the generator crashed" } as const;
  useSeeds.setPath("error", "the generator crashed");
  show({ ...running, end }, false);
  const steps = screen.getByLabelText("Steps");
  const alert = screen.getByRole("alert");
  expect(alert.textContent).toContain("the generator crashed");
  expect(
    steps.compareDocumentPosition(alert) & Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBeTruthy();
});

test("a job that failed before any step still says why", () => {
  useSeeds.setPath("error", "Already writing a seed");
  useSeeds.setPath("steps", null);
  render(<GenerateSteps />);
  expect(screen.getByRole("alert").textContent).toContain(
    "Already writing a seed",
  );
});

test("a seed whose mods overlapped says what each lost, once built", () => {
  const line = "hd-icons: 2 files left to fake-model-mod";
  const pieces = ["Fake/One.bntx.zs", "Fake/Two.bntx.zs"];
  useSeeds.setPath("modNotes", [{ line, pieces }]);
  show(running, true);
  expect(screen.queryByText(line)).toBeNull();
  cleanup();
  show(running, false);
  const list = screen.getByRole("list", { name: "Mod overlaps" });
  expect(list.textContent).toBe(line + pieces.join(""));
  expect(screen.getByText(line).closest("details")?.open).toBe(true);
});

test("a note naming many pieces opens to them on a click", () => {
  const pieces = Array.from({ length: 6 }, (_, i) => `Fake/Line${i}.msbt:Fake`);
  const line = "fake-text: 6 text lines left as the seed wrote them";
  useSeeds.setPath("modNotes", [
    { line, pieces },
    { line: "fake-gone: folder not found, skipped", pieces: [] },
  ]);
  show(running, false);
  const summary = screen.getByText(line);
  expect(summary.closest("details")?.open).toBe(false);
  fireEvent.click(summary);
  expect(summary.closest("details")?.open).toBe(true);
  expect(screen.getByText("fake-gone: folder not found, skipped")).toBeTruthy();
});
