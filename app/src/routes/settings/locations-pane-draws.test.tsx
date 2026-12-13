import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { PlandoCheck, PlandoOptions } from "@/bindings";
import { type FullConfig, full } from "@/lib/config";
import { ScopeContext } from "@/lib/scope";
import { LocationsPane } from "@/routes/settings/locations-pane";
import { useConfig } from "@/stores/config";
import { useSeeds } from "@/stores/seeds";

/** How often the pane drew its rows and area headers: a row ends in an
 * arrow, an area header in a chevron, so each draw of one is a draw of the
 * other. */
const draws = vi.hoisted(() => ({ rows: 0, areas: 0 }));
vi.mock("lucide-react", async (original) => {
  const real = await original<typeof import("lucide-react")>();
  const counted =
    (Icon: typeof real.ArrowLeft, key: keyof typeof draws) =>
    (props: object) => {
      draws[key]++;
      return <Icon {...props} />;
    };
  return {
    ...real,
    ArrowLeft: counted(real.ArrowLeft, "rows"),
    ArrowRight: counted(real.ArrowRight, "rows"),
    ChevronRight: counted(real.ChevronRight, "areas"),
  };
});

/** The save a test holds open, to look at the pane while it runs. */
let finish: () => void = () => {};
const setConfig = vi.fn(
  (_c: FullConfig) =>
    new Promise((done) => {
      finish = () => done({ status: "ok", data: [] });
    }),
);

const AREAS = ["Kokiri Forest", "Lost Woods", "Goron City", "Zora River"];
const CHECKS: PlandoCheck[] = AREAS.flatMap((area) =>
  [1, 2, 3, 4, 5].map((n) => ({
    hash: `${area} ${n}`,
    area,
    place: `Fake ${n}`,
    name: `${area} Fake ${n}`,
    vanilla: "Blue Rupee",
    needs: null,
  })),
);
const OPTIONS: PlandoOptions = {
  checks: CHECKS,
  items: [],
  outside: [],
  error: null,
};
const plandoOptions = vi.fn(async () => ({ status: "ok", data: OPTIONS }));

/** What the run's draft holds, as the backend keeps it. */
const runDraft = vi.fn(async () => ({
  status: "ok",
  data: { exclude: [], settings: { "fake-setting": true } },
}));
const runSaveDraft = vi.fn(async () => ({ status: "ok", data: null }));

vi.mock("@/bindings", () => ({
  commands: {
    runDraft: () => runDraft(),
    runSaveDraft: () => runSaveDraft(),
    plandoOptions: () => plandoOptions(),
    setConfig: (c: FullConfig) => setConfig(c),
  },
}));

beforeEach(() => {
  useSeeds.setPath("status", { game: true, targets: [] });
  useConfig.setPath("schema", []);
  useConfig.setPath("config", full({ exclude: [`${AREAS[1]} Fake 1`] }));
});

afterEach(() => {
  cleanup();
  setConfig.mockClear();
  plandoOptions.mockClear();
  runSaveDraft.mockClear();
});

async function shown() {
  render(<LocationsPane />);
  fireEvent.click(await screen.findByRole("button", { name: "Open all" }));
  await screen.findByRole("button", { name: "Exclude Kokiri Forest Fake 1" });
}

/** Clicks a row, lets its save finish and waits for the check to move. */
async function click(label: string) {
  fireEvent.click(screen.getByRole("button", { name: label }));
  await waitFor(() => expect(setConfig).toHaveBeenCalled());
  finish();
  await screen.findByRole("button", {
    name: label.replace("Exclude", "Include"),
  });
}

test("a row click draws only the rows and area headers that moved", async () => {
  await shown();
  const before = { ...draws };
  await click("Exclude Kokiri Forest Fake 1");
  // The row is drawn once, in its new column. Its area's header is drawn in
  // each column, the one it left and the one it joined.
  expect(draws.rows - before.rows).toBe(1);
  expect(draws.areas - before.areas).toBeLessThanOrEqual(2);
});

test("a row click does not read the options again", async () => {
  await shown();
  const before = plandoOptions.mock.calls.length;
  await click("Exclude Kokiri Forest Fake 1");
  expect(plandoOptions.mock.calls.length - before).toBe(0);
});

test("no row is disabled while a click saves", async () => {
  await shown();
  fireEvent.click(
    screen.getByRole("button", { name: "Exclude Kokiri Forest Fake 1" }),
  );
  await waitFor(() => expect(setConfig).toHaveBeenCalledTimes(1));
  const rows = screen
    .getAllByRole("button")
    .filter((b) => /^(Exclude|Include) .+ Fake \d$/.test(b.ariaLabel ?? ""));
  expect(rows.length).toBeGreaterThan(10);
  expect(rows.filter((b) => (b as HTMLButtonElement).disabled)).toEqual([]);
  finish();
});

test("a row click in a run's draft does not read the options again", async () => {
  render(
    <ScopeContext value={{ Run: "FakeRun" }}>
      <LocationsPane />
    </ScopeContext>,
  );
  fireEvent.click(await screen.findByRole("button", { name: "Open all" }));
  const exclude = await screen.findByRole("button", {
    name: "Exclude Kokiri Forest Fake 1",
  });
  // The draft's own read reads the options once more, which isn't the click.
  await waitFor(() => expect(plandoOptions).toHaveBeenCalledTimes(2));
  fireEvent.click(exclude);
  await waitFor(() => expect(runSaveDraft).toHaveBeenCalledTimes(1));
  await screen.findByRole("button", { name: "Include Kokiri Forest Fake 1" });
  expect(plandoOptions).toHaveBeenCalledTimes(2);
});
