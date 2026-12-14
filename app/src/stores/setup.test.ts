import { afterEach, expect, test } from "vitest";
import { full } from "@/lib/config";
import { useConfig } from "@/stores/config";
import { useRuns } from "@/stores/runs";
import {
  decideSetup,
  missingStep,
  openSetup,
  START,
  useSetup,
} from "@/stores/setup";
import { runRow } from "@/test/fixtures";

afterEach(() => {
  useSetup.setState({ open: undefined, step: 0 });
  useRuns.setState({ rows: [] });
});

const TARGET = { name: "Emu", app: "/a", mod_dir: "/m" };

function setUp(config: Parameters<typeof full>[0], rows = [runRow()]) {
  useConfig.setPath("config", full(config));
  useRuns.setState({ rows });
}

test("it opens on the first thing missing", () => {
  setUp({}, []);
  decideSetup();
  expect(useSetup.getState()).toMatchObject({ open: true, step: 0 });
  setUp({ game: "/oot.nup" }, []);
  decideSetup();
  expect(useSetup.getState().step).toBe(1);
  setUp({ game: "/oot.nup", targets: [TARGET] }, []);
  decideSetup();
  expect(useSetup.getState().step).toBe(2);
});

test("an existing setup, with a dump, a target and a run, never opens it", () => {
  setUp({ game: "/oot.nup", targets: [TARGET] });
  decideSetup();
  expect(useSetup.getState().open).toBe(false);
  expect(missingStep()).toBeNull();
});

test("a test run made by the CLI is no run until developer tools show it", () => {
  const test = [runRow({ test: true })];
  setUp({ game: "/oot.nup", targets: [TARGET] }, test);
  expect(missingStep()).toBe(2);
  setUp({ game: "/oot.nup", targets: [TARGET], dev_tools: true }, test);
  expect(missingStep()).toBeNull();
});

test("the stepper starts with fresh answers, taken from the config", () => {
  setUp({ game: "/oot.nup", game_assets: false, targets: [TARGET] }, []);
  useSetup.setState({
    icons: true,
    where: { ...START, done: true },
    run: { target: "Emu", name: "x", note: "y" },
    hadTargets: false,
  });
  openSetup(1);
  expect(useSetup.getState()).toMatchObject({
    open: true,
    step: 1,
    icons: false,
    where: START,
    run: { target: "", name: "", note: "" },
    hadTargets: true,
  });
});
