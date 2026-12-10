import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands, type Playthrough } from "@/bindings";
import { toasts } from "@/lib/toast";
import {
  generateRun,
  launchRun,
  reinstallRun,
  rerollRun,
  restyleRun,
} from "@/stores/run-play";
import { useRuns } from "@/stores/runs";
import { installed, useSeeds } from "@/stores/seeds";
import { runRow, summary } from "@/test/fixtures";
import { toasted } from "@/test/toasts";

beforeEach(() => mockIPC(() => {}));
afterEach(() => {
  vi.restoreAllMocks();
  clearMocks();
});

const run = runRow().run;
const made: Playthrough = { ...run, seed: "7" };

/** The runs, read again as `rows`, and status and history unchanged. */
function backend(rows = [runRow({}, { state: "ready", seed: summary() })]) {
  vi.spyOn(commands, "status").mockResolvedValue({
    status: "ok",
    data: { game: true, targets: [] },
  });
  vi.spyOn(commands, "history").mockResolvedValue({
    status: "ok",
    data: { installed: null, entries: [], ap_refresh: false },
  });
  return vi
    .spyOn(commands, "runs")
    .mockResolvedValue({ status: "ok", data: rows });
}

test("generating builds the run's seed, typed or blank, and reads the runs again", async () => {
  const runs = backend();
  const generate = vi
    .spyOn(commands, "runGenerate")
    .mockResolvedValue({ status: "ok", data: made });
  expect(await generateRun(run.id, "42")).toBe(true);
  expect(generate).toHaveBeenCalledWith(run.id, "42", expect.anything());
  expect(runs).toHaveBeenCalledOnce();
  expect(useRuns.getState().rows[0]?.state).toBe("ready");
  await generateRun(run.id, null);
  expect(generate).toHaveBeenLastCalledWith(run.id, null, expect.anything());
  expect(useSeeds.getState().generating).toBe(false);
});

test("a run's steps carry its id, for the toast to open its page", async () => {
  backend();
  vi.spyOn(commands, "runGenerate").mockImplementation(async () => {
    expect(useSeeds.getState().steps?.of).toEqual({ run: run.id });
    return { status: "ok", data: made };
  });
  await generateRun(run.id, null);
  expect.assertions(1);
});

test("rerolling asks for a new seed of the same draft", async () => {
  backend();
  const reroll = vi
    .spyOn(commands, "runReroll")
    .mockResolvedValue({ status: "ok", data: made });
  expect(await rerollRun(run.id)).toBe(true);
  expect(reroll).toHaveBeenCalledWith(run.id, null, expect.anything());
});

test("changing the seed passes a number or a share string, and a string's settings are read back", async () => {
  backend();
  const reroll = vi
    .spyOn(commands, "runReroll")
    .mockResolvedValue({ status: "ok", data: made });
  const draft = vi
    .spyOn(commands, "runDraft")
    .mockResolvedValue({ status: "ok", data: {} as never });
  await rerollRun(run.id, "77");
  expect(reroll).toHaveBeenLastCalledWith(run.id, "77", expect.anything());
  expect(draft).not.toHaveBeenCalled();
  await rerollRun(run.id, "ZR2-FAKE");
  expect(reroll).toHaveBeenLastCalledWith(
    run.id,
    "ZR2-FAKE",
    expect.anything(),
  );
  expect(draft).toHaveBeenCalledWith(run.id);
});

test("launching words its toast as starting, and says nothing once done", async () => {
  backend();
  vi.spyOn(commands, "runLaunch").mockImplementation(async () => {
    expect(useSeeds.getState().steps?.of).toEqual({
      run: run.id,
      working: "Starting",
      done: "",
    });
    return { status: "ok", data: made };
  });
  expect(await launchRun(run.id)).toBe(true);
  expect.assertions(2);
});

test("launching and restyling count every build step, since either can install the seed again", async () => {
  backend();
  const totals: (number | undefined)[] = [];
  const total = async () => {
    totals.push(useSeeds.getState().steps?.total);
    return { status: "ok" as const, data: made };
  };
  vi.spyOn(commands, "runLaunch").mockImplementation(total);
  vi.spyOn(commands, "runRestyle").mockImplementation(async () => {
    await total();
    return { status: "ok", data: null };
  });
  await launchRun(run.id);
  await restyleRun(run.id);
  expect(totals).toEqual([installed(), installed()]);
});

test("restyling words its toast as applying colors", async () => {
  backend();
  vi.spyOn(commands, "runRestyle").mockResolvedValue({
    status: "ok",
    data: null,
  });
  await restyleRun(run.id);
  expect(useSeeds.getState().steps?.of?.working).toBe("Applying");
});

test("reinstalling builds the run's seed again with this app, in every build step", async () => {
  backend();
  const reinstall = vi
    .spyOn(commands, "runReinstall")
    .mockImplementation(async () => {
      expect(useSeeds.getState().steps?.total).toBe(installed());
      expect(useSeeds.getState().steps?.of?.working).toBe("Reinstalling");
      return { status: "ok", data: null };
    });
  expect(await reinstallRun(run.id)).toBe(true);
  expect(reinstall).toHaveBeenCalledWith(run.id, expect.anything());
});

test("a failure toasts why, says it didn't finish, and still reads the runs", async () => {
  const runs = backend();
  vi.spyOn(commands, "runLaunch").mockResolvedValue({
    status: "error",
    error: "FakeRefusal",
  });
  expect(await launchRun(run.id)).toBe(false);
  await toasted("FakeRefusal");
  expect(toasts().filter((t) => t.kind === "error")).toHaveLength(1);
  expect(runs).toHaveBeenCalledOnce();
});

test("an Archipelago run's steps are the slot's", async () => {
  backend();
  useRuns.setState({
    rows: [runRow({ kind: { type: "ap", file: "/f.apznx" } })],
    loaded: true,
  });
  vi.spyOn(commands, "runGenerate").mockImplementation(async () => {
    expect(useSeeds.getState().steps?.ap).toBe(true);
    return { status: "ok", data: made };
  });
  await generateRun(run.id, null);
  expect.assertions(1);
});

test("a built seed's mod notes show once it's in the list", async () => {
  const lost = [{ line: "FakeMod lost a file", pieces: [] }];
  backend([
    runRow({}, { state: "ready", seed: summary({ custom_files: lost }) }),
  ]);
  vi.spyOn(commands, "runGenerate").mockResolvedValue({
    status: "ok",
    data: made,
  });
  await generateRun(run.id, null);
  expect(useSeeds.getState().modNotes).toEqual(lost);
});
