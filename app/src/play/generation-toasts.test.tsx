import { act, cleanup, render } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { StepEvent } from "@/bindings";
import { toasts } from "@/lib/toast";
import { GenerateSteps } from "@/play/generate-steps";
import { GenerationToasts } from "@/play/generation-toasts";
import { stepped, useSeeds } from "@/stores/seeds";

vi.mock("@/bindings", () => ({
  STEPS: [],
  commands: { appLogWrite: () => Promise.resolve() },
}));

afterEach(cleanup);

const events: StepEvent[] = [
  { kind: "began", step: "dump" },
  { kind: "ended", step: "dump", detail: "", secs: 0.4 },
  { kind: "began", step: "checks" },
];

/** A run that's reading checks, on a page that does or doesn't list steps. */
function run(listing: boolean) {
  render(
    <>
      <GenerationToasts />
      {listing && <GenerateSteps />}
    </>,
  );
  act(() => {
    useSeeds.setPath("steps", {
      ...events.reduce(stepped, { rows: [], end: null, secs: 0 }),
      total: 7,
    });
    useSeeds.setPath("generating", true);
  });
}

test("a run off the Play page toasts its progress", () => {
  run(false);
  const progress = toasts()[0];
  expect(progress?.kind).toBe("progress");
  expect(progress?.step).toBe("Checks (2/7)");
});

test("a run on the Play page toasts nothing: the step list says it", () => {
  run(true);
  expect(toasts()).toEqual([]);
});

test("a finished run off the page turns its toast into the result", () => {
  run(false);
  act(() => {
    useSeeds.setPath("steps", (s) =>
      s ? stepped(s, { kind: "end", end: { kind: "done" }, secs: 3 }) : s,
    );
    useSeeds.setPath("generating", false);
  });
  expect(toasts().map((t) => [t.kind, t.text])).toEqual([
    ["success", "Seed ready"],
  ]);
});

test("opening the Play page takes the progress toast away", () => {
  run(false);
  expect(toasts()).toHaveLength(1);
  render(<GenerateSteps />);
  expect(toasts()).toEqual([]);
});
