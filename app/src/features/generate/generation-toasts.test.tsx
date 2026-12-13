import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { commands, type StepEvent } from "@/bindings";
import { Toaster } from "@/components/ui/toast";
import { GenerateSteps } from "@/features/generate/generate-steps";
import { GenerationToasts } from "@/features/generate/generation-toasts";
import { toasts } from "@/lib/toast";
import { useRoute } from "@/stores/route";
import { stepped, useSeeds } from "@/stores/seeds";

vi.mock("@/bindings", () => ({
  STEPS: [],
  commands: {
    appLogWrite: () => Promise.resolve(),
    stopGenerate: vi.fn(() => Promise.resolve()),
  },
}));

afterEach(() => {
  cleanup();
  useSeeds.setPath("stopping", false);
});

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
      <Toaster />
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

test("a run with its own step list on screen toasts nothing: the list says it", () => {
  run(true);
  expect(toasts()).toEqual([]);
});

test("another playthrough's step list on screen still toasts the run", () => {
  run(false);
  act(() => useSeeds.setPath("steps.of", { run: "fake-run" }));
  render(<GenerateSteps run="other-run" />);
  expect(toasts()[0]?.kind).toBe("progress");
});

test("opening the run's own page takes the progress toast away, leaving it brings it back", () => {
  run(false);
  act(() => useSeeds.setPath("steps.of", { run: "fake-run" }));
  const page = render(<GenerateSteps run="fake-run" />);
  expect(toasts()).toEqual([]);
  page.unmount();
  expect(toasts()[0]?.kind).toBe("progress");
});

test("a run that ends on its own page leaves no result toast", () => {
  run(true);
  act(() => {
    useSeeds.setPath("steps", (s) =>
      s ? stepped(s, { kind: "end", end: { kind: "done" }, secs: 3 }) : s,
    );
    useSeeds.setPath("generating", false);
  });
  expect(toasts()).toEqual([]);
});

test("Stop on the progress toast stops the run, and the toast stays saying so", () => {
  run(false);
  fireEvent.click(screen.getByRole("button", { name: "Stop" }));
  expect(commands.stopGenerate).toHaveBeenCalled();
  expect(toasts()[0]?.text).toBe("Stopping");
  expect(toasts()[0]?.action).toBeUndefined();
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

/** A run for a playthrough, worded `of`, that has ended. */
function ended(of: { run: string; working?: string; done?: string }) {
  run(false);
  act(() => {
    useSeeds.setPath("steps", (s) =>
      s
        ? stepped({ ...s, of }, { kind: "end", end: { kind: "done" }, secs: 3 })
        : s,
    );
  });
}

test("a playthrough's run says its own words while it works and when it's done", () => {
  run(false);
  act(() => useSeeds.setPath("steps.of", { run: "r", working: "Starting" }));
  expect(toasts()[0]?.text).toBe("Starting");
  act(() => {
    useSeeds.setPath("steps", (s) =>
      s
        ? stepped(
            { ...s, of: { run: "r", done: "Applied" } },
            { kind: "end", end: { kind: "done" }, secs: 1 },
          )
        : s,
    );
    useSeeds.setPath("generating", false);
  });
  expect(toasts().map((t) => [t.kind, t.text])).toEqual([
    ["success", "Applied"],
  ]);
});

test("a run with no words for its end leaves no toast", () => {
  ended({ run: "r", working: "Starting", done: "" });
  act(() => useSeeds.setPath("generating", false));
  expect(toasts()).toEqual([]);
});

test("a playthrough's toast opens that playthrough's Play page", () => {
  run(false);
  act(() => useSeeds.setPath("steps.of", { run: "fake-run" }));
  act(() => toasts()[0]?.onOpen?.());
  expect(useRoute.getState()).toMatchObject({ tab: "Play", run: "fake-run" });
});
