import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Target } from "@/bindings";
import {
  changeCard,
  dropTargetsDraft,
  useCardKeys,
  useTargetsEdited,
} from "@/features/targets/targets-cards";
import { full } from "@/lib/config";
import { RequestProvider } from "@/lib/request-provider";
import { ScopeContext } from "@/lib/scope";
import { RandomizeButton } from "@/routes/settings/randomize-button";
import { PaneResetButton } from "@/routes/settings/shared/pane-reset-button";
import { useConfig } from "@/stores/config";
import { fullDraft, useRunDrafts } from "@/stores/draft";
import { dropRoll, keepRoll } from "@/stores/roll-undo";

/** How often each control drew: Randomize ends in a shuffle icon, a pane's
 * reset leads with its rotate icon, and the probes count themselves. */
const draws = vi.hoisted(() => ({ randomize: 0, reset: 0, edited: 0 }));
vi.mock("lucide-react", async (original) => {
  const real = await original<typeof import("lucide-react")>();
  const counted =
    (Icon: typeof real.Shuffle, key: keyof typeof draws) => (props: object) => {
      draws[key]++;
      return <Icon {...props} />;
    };
  return {
    ...real,
    Shuffle: counted(real.Shuffle, "randomize"),
    RotateCcw: counted(real.RotateCcw, "reset"),
  };
});

beforeEach(() => {
  useConfig.setPath("schema", []);
  useConfig.setPath("config", full({}));
});

afterEach(() => {
  cleanup();
  dropTargetsDraft();
  dropRoll();
  vi.restoreAllMocks();
});

const edit = (settings: Record<string, boolean>) =>
  act(() => useConfig.setPath("config.settings", settings));

test("a setting edit does not draw Randomize again", () => {
  render(
    <RequestProvider>
      <RandomizeButton />
    </RequestProvider>,
  );
  // The counter sees a draw at all.
  expect(draws.randomize).toBeGreaterThan(0);
  const before = draws.randomize;
  edit({ "fake-a": true });
  edit({ "fake-a": true, "fake-b": true });
  expect(draws.randomize - before).toBe(0);
});

test("a setting edit does not draw a colors reset again", () => {
  render(
    <RequestProvider>
      <PaneResetButton pane="colors" />
    </RequestProvider>,
  );
  expect(draws.reset).toBeGreaterThan(0);
  const before = draws.reset;
  edit({ "fake-a": true });
  edit({ "fake-a": true, "fake-b": true });
  expect(draws.reset - before).toBe(0);
});

/** Settings `fake-0` to `fake-19`, all on. */
const ALL_ON = Object.fromEntries(
  Array.from({ length: 20 }, (_, i) => [`fake-${i}`, true]),
);

test("a settings edit works out whether Undo holds once", () => {
  useConfig.setPath("config.settings", ALL_ON);
  keepRoll({ run: null, before: {}, after: ALL_ON });
  render(
    <RequestProvider>
      <RandomizeButton />
    </RequestProvider>,
  );
  expect(screen.getByRole("button", { name: "Undo" })).toBeTruthy();
  const stringify = vi.spyOn(JSON, "stringify");
  // The last key differs, so the comparison reads every setting.
  edit({ ...ALL_ON, "fake-19": false });
  expect(screen.queryByRole("button", { name: "Undo" })).toBeNull();
  // One comparison of 20 settings, each stringified on both sides.
  const settings = stringify.mock.calls.filter(([v]) => typeof v === "boolean");
  expect(settings.length).toBe(40);
});

test("a settings edit works out whether a colors reset changes anything once", () => {
  render(
    <RequestProvider>
      <PaneResetButton pane="colors" />
    </RequestProvider>,
  );
  const stringify = vi.spyOn(JSON, "stringify");
  edit({ "fake-a": true });
  // With no seed both ways reset to the same base, compared once: the
  // colors, the season and the lights, both sides of each stringified.
  const compared = stringify.mock.calls.filter(([v]) => !Array.isArray(v));
  expect(compared.length).toBe(6);
});

/** Writes run `r1`'s draft, as a save of it does. */
const editRun = (settings: Record<string, boolean>) =>
  act(() =>
    useRunDrafts.setPath("drafts.r1", fullDraft({ settings, place: {} })),
  );

test("a run's draft edit does not draw Randomize again", () => {
  editRun({});
  render(
    <ScopeContext value={{ Run: "r1" }}>
      <RequestProvider>
        <RandomizeButton />
      </RequestProvider>
    </ScopeContext>,
  );
  expect(draws.randomize).toBeGreaterThan(0);
  const before = draws.randomize;
  editRun({ "fake-a": true });
  editRun({ "fake-a": true, "fake-b": true });
  expect(draws.randomize - before).toBe(0);
});

test("a run's draft edit does not draw a colors reset again", () => {
  editRun({});
  render(
    <ScopeContext value={{ Run: "r1" }}>
      <RequestProvider>
        <PaneResetButton pane="colors" />
      </RequestProvider>
    </ScopeContext>,
  );
  expect(draws.reset).toBeGreaterThan(0);
  const before = draws.reset;
  editRun({ "fake-a": true });
  editRun({ "fake-a": true, "fake-b": true });
  expect(draws.reset - before).toBe(0);
});

const target = (name: string): Target => ({
  name,
  app: "app",
  mod_dir: "mods",
});

/** The cards' keys, as the form reads them. */
let keys: string[] = [];

// biome-ignore lint/style/useComponentExportOnlyModules: a test file never hot reloads
function Form() {
  keys = useCardKeys();

  return null;
}

/** The sidebar's flag, counting its draws. */
// biome-ignore lint/style/useComponentExportOnlyModules: a test file never hot reloads
function Flag() {
  draws.edited++;

  return <>{String(useTargetsEdited())}</>;
}

test("an edit to a target card draws the sidebar's edited flag only when it flips", () => {
  useConfig.setPath("config.targets", [target("Main")]);
  const view = render(
    <>
      <Form />
      <Flag />
    </>,
  );
  expect(draws.edited).toBeGreaterThan(0);
  const rename = (name: string) =>
    act(() => changeCard(keys[0] as string, { name }));
  rename("Main 1");
  expect(view.container.textContent).toBe("true");
  const before = draws.edited;
  rename("Main 12");
  rename("Main 123");
  expect(view.container.textContent).toBe("true");
  expect(draws.edited - before).toBe(0);
  rename("Main");
  expect(view.container.textContent).toBe("false");
});
