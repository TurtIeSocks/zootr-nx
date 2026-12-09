import { afterEach, expect, test, vi } from "vitest";
import { commands } from "@/bindings";
import { useRunDrafts } from "@/stores/draft";
import { ROUTE, useRoute } from "@/stores/route";
import {
  createRun,
  deleteRun,
  listed,
  load,
  nextName,
  replaceSlotFile,
  useRuns,
} from "@/stores/runs";
import { runRow } from "@/test/fixtures";

afterEach(() => vi.restoreAllMocks());

const at = (id: string, over: Parameters<typeof runRow>[0] = {}) =>
  runRow({ id, name: id, ...over });

test("runs list the most recently played first, the unplayed by when made", () => {
  const rows = [
    at("old", { created: 1, played: 50 }),
    at("new", { created: 100 }),
    at("recent", { created: 2, played: 200 }),
  ];
  expect(listed(rows, false).map((r) => r.run.id)).toEqual([
    "recent",
    "new",
    "old",
  ]);
});

test("test runs list only with developer tools on", () => {
  const rows = [at("mine"), at("cli", { test: true })];
  expect(listed(rows, false).map((r) => r.run.id)).toEqual(["mine"]);
  expect(listed(rows, true)).toHaveLength(2);
});

test("a blank name is the first Run N not taken", () => {
  expect(nextName([])).toBe("Playthrough 1");
  expect(nextName([at("a", { name: "Playthrough 1" })])).toBe("Playthrough 2");
  expect(
    nextName([
      at("a", { name: "Playthrough 2" }),
      at("b", { name: "Gauntlet" }),
    ]),
  ).toBe("Playthrough 3");
  // It counts from how many runs there are, as the backend does.
  expect(
    nextName([
      at("a", { name: "Playthrough 3" }),
      at("b", { name: "Gauntlet" }),
    ]),
  ).toBe("Playthrough 4");
});

test("load keeps the rows it had when nothing changed, and says why it failed", async () => {
  const rows = [at("a")];
  const read = vi
    .spyOn(commands, "runs")
    .mockResolvedValue({ status: "ok", data: rows });
  await load();
  const first = useRuns.getState().rows;
  expect(useRuns.getState().loaded).toBe(true);
  read.mockResolvedValue({ status: "ok", data: structuredClone(rows) });
  await load();
  expect(useRuns.getState().rows).toBe(first);
  read.mockResolvedValue({ status: "error", error: "no index" });
  await load();
  expect(useRuns.getState().error).toBe("no index");
});

test("creating a run reads the list again", async () => {
  const made = at("b").run;
  const create = vi
    .spyOn(commands, "runCreate")
    .mockResolvedValue({ status: "ok", data: made });
  vi.spyOn(commands, "runs").mockResolvedValue({
    status: "ok",
    data: [at("b")],
  });
  await expect(createRun("Emu", "b", "", { type: "standard" })).resolves.toBe(
    made,
  );
  expect(create).toHaveBeenCalledWith("Emu", "b", "", { type: "standard" });
  expect(useRuns.getState().rows).toHaveLength(1);
});

test("deleting the run that is open leaves it", async () => {
  vi.spyOn(commands, "runDelete").mockResolvedValue({
    status: "ok",
    data: null,
  });
  vi.spyOn(commands, "runs").mockResolvedValue({ status: "ok", data: [] });
  useRoute.setState({ ...ROUTE, tab: "Map", run: "a" });
  await deleteRun("a");
  expect(useRoute.getState()).toMatchObject({ tab: "Play", run: null });
  useRoute.setState({ ...ROUTE, run: "other" });
  await deleteRun("a");
  expect(useRoute.getState().run).toBe("other");
});

test("a new slot file goes with the run's name, note and target, and its draft is read again", async () => {
  const row = at("a", { name: "Mine", note: "keep", target: "FakeTarget" });
  const update = vi
    .spyOn(commands, "runUpdate")
    .mockResolvedValue({ status: "ok", data: row.run });
  vi.spyOn(commands, "runs").mockResolvedValue({ status: "ok", data: [row] });
  useRunDrafts.setState({ drafts: { a: {} as never } });
  await replaceSlotFile(row, "/fake/New.apznx");
  expect(update).toHaveBeenCalledWith(
    "a",
    "Mine",
    "keep",
    "FakeTarget",
    "/fake/New.apznx",
  );
  expect(useRunDrafts.getState().drafts.a).toBeUndefined();
});

test("a slot file the backend refuses throws why, and keeps the draft", async () => {
  const row = at("a");
  vi.spyOn(commands, "runUpdate").mockResolvedValue({
    status: "error",
    error: "a seed for Other, not znx",
  });
  useRunDrafts.setState({ drafts: { a: {} as never } });
  await expect(replaceSlotFile(row, "/fake/New.apznx")).rejects.toThrow(
    "a seed for Other, not znx",
  );
  expect(useRunDrafts.getState().drafts.a).toBeDefined();
});
