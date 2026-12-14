import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { DevActor, DevNear, DevState } from "@/bindings";
import { Activity } from "@/routes/dev/activity";
import { ActorsTab } from "@/routes/dev/actors-tab/actors-tab";
import { LiveReads } from "@/routes/dev/live-reads";
import { FOLLOW_MS, RETRY_MS } from "@/routes/dev/use-live-actors";
import { useDev } from "@/stores/dev";
import { useUi } from "@/stores/ui";

type Result<T> = { status: "ok"; data: T };
const ok = <T,>(data: T): Promise<Result<T>> =>
  Promise.resolve({ status: "ok", data });

const near = (
  actor: string,
  hash: string,
  distance: number,
  hidden: DevNear["hidden"] = "shown",
  label: string | null = null,
): DevNear => ({ actor, hash, distance, hidden, label, check: null });

const placed = (
  actor: string,
  hash: string,
  x: number,
  label: string | null = null,
  check: string | null = null,
): DevActor => ({ actor, hash, label, check, pos: [x, 0, 0] });

/** What the game holds: the map's placements, its live actors, and which
 * placements are live. Link stands at the origin. */
const world = {
  placed: [] as DevActor[],
  list: [] as DevNear[],
  live: new Set<string>(),
};
const devNearby = vi.fn(() => ok(world.list));
const devHide = vi.fn((hashes: string[], _on: boolean) =>
  ok(hashes.filter((h) => world.live.has(h))),
);
const devWarp = vi.fn((hash: string, side: string) =>
  ok(`warped beside ${hash} ${side}`),
);
const devLink = vi.fn(() => ok([0, 0, 0]));

vi.mock("@/bindings", () => ({
  commands: {
    devNearby: () => devNearby(),
    devHide: (h: string[], on: boolean) => devHide(h, on),
    devWarp: (h: string, s: string) => devWarp(h, s),
    devActors: () => ok(world.placed),
    devLink: () => devLink(),
  },
}));

/** The Actors tab as the window holds it: its reads, and the activity
 * line its results land in. */
const actorsTab = (
  <>
    <LiveReads />
    <ActorsTab />
    <Activity />
  </>
);

const state = (map: string, loading = false): DevState => ({
  map,
  child: true,
  loading,
  event: false,
  switches: { health: false, magic: false, resources: false },
});

/** Link stands on `map`, the game answering. */
const onMap = (map: string, loading = false) =>
  act(() => {
    useDev.setPath("game", { state: state(map, loading) });
  });

beforeEach(() => {
  world.placed = [
    placed("Obj_FakeRock", "1", 1.5),
    placed("Land_FakeIvy", "2", 3.25, "FakeIvy_000"),
    placed("Land_FakeIvy", "3", 4),
    placed("Npc_FakeWaiting", "4", 6),
    placed("Obj_FakeAway", "4711", 8),
  ];
  world.list = [
    near("Obj_FakeRock", "1", 1.5),
    near("Land_FakeIvy", "2", 3.25, "shown", "FakeIvy_000"),
    near("Land_FakeIvy", "3", 4),
    near("Npc_FakeWaiting", "4", 6, "game"),
  ];
  world.live = new Set(["1", "2", "3", "4"]);
  useDev.setPath("live", { read: { status: "loading" }, at: 0, hidden: [] });
  useDev.setPath("game", { state: state("FakeHill_Child") });
  useDev.setPath("activity", { open: false, log: [], running: null });
  useUi.setPath("dev.actors", { query: "", sort: "distance", follow: false });
  useUi.setPath("dev.stars.actors", []);
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  vi.useRealTimers();
});

const list = () => screen.findByRole("list", { name: /^Actors in/ });
const rows = async () =>
  within(await list())
    .getAllByRole("listitem")
    .map((r) => r.textContent);
/** A row's eye: Hide or Show, whichever it says now. */
const eye = (name: string) =>
  within(screen.getByRole("list", { name: /^Actors in/ })).getByRole("button", {
    name: new RegExp(`^(Hide|Show) ${name}$`),
  });
/** Waits for the list to show the live read, the rock's eye on, then
 * reads the distances, which only Refresh and Follow do. */
const ready = async () => {
  await vi.waitFor(() =>
    expect(eye("Obj_FakeRock").hasAttribute("disabled")).toBe(false),
  );
  fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
  await screen.findByText("1.5 m");
};

test("each row is an eye, its name and distance, and a star", async () => {
  render(actorsTab);
  await ready();
  expect(await rows()).toEqual([
    "Obj_FakeRock1.5 m",
    "Land_FakeIvyFakeIvy_0003.3 m",
    "Land_FakeIvy#24.0 m",
    "Npc_FakeWaiting6.0 m",
    "Obj_FakeAway8.0 m",
  ]);
  const rock = within(await list()).getAllByRole("listitem")[0];
  if (!rock) throw new Error("no rock");
  expect(
    within(rock)
      .getAllByRole("button")
      .map((b) => b.getAttribute("aria-label")),
  ).toEqual([
    "Hide Obj_FakeRock",
    "Warp beside Obj_FakeRock",
    "Star Obj_FakeRock",
  ]);
});

test("the eye is off for an actor the game hides or hasn't loaded", async () => {
  render(actorsTab);
  await ready();
  expect(eye("Npc_FakeWaiting").hasAttribute("disabled")).toBe(true);
  expect(eye("Obj_FakeAway").hasAttribute("disabled")).toBe(true);
});

test("the eye hides the actor and shows it again", async () => {
  render(actorsTab);
  await ready();
  fireEvent.click(eye("Obj_FakeRock"));
  await vi.waitFor(() =>
    expect(eye("Obj_FakeRock").getAttribute("aria-pressed")).toBe("true"),
  );
  expect(devHide).toHaveBeenCalledWith(["1"], true);
  expect(screen.getByRole("status").textContent).toBe(
    "Hid Obj_FakeRock in FakeHill_Child",
  );
  expect(useDev.getPath("live.hidden")).toEqual([
    { hash: "1", actor: "Obj_FakeRock", label: null, map: "FakeHill_Child" },
  ]);
  expect(within(await list()).getByText("Obj_FakeRock").className).toContain(
    "line-through",
  );

  fireEvent.click(eye("Obj_FakeRock"));
  await vi.waitFor(() =>
    expect(eye("Obj_FakeRock").getAttribute("aria-pressed")).toBe("false"),
  );
  expect(devHide).toHaveBeenLastCalledWith(["1"], false);
  expect(useDev.getPath("live.hidden")).toEqual([]);
});

test("an actor gone since the read says so and isn't listed hidden", async () => {
  render(actorsTab);
  await ready();
  world.live.delete("1");
  fireEvent.click(eye("Obj_FakeRock"));
  expect((await screen.findByRole("alert")).textContent).toBe(
    "Couldn't hide Obj_FakeRock: Obj_FakeRock isn't live anymore. Refresh the list",
  );
  expect(useDev.getPath("live.hidden")).toEqual([]);
});

test("Show all shows every hidden actor, on any map, and is off with none", async () => {
  render(actorsTab);
  await ready();
  const all = screen.getByRole("button", { name: "Show all" });
  expect(all.hasAttribute("disabled")).toBe(true);
  for (const name of ["Obj_FakeRock", "Land_FakeIvy FakeIvy_000"]) {
    fireEvent.click(eye(name));
    await vi.waitFor(() =>
      expect(eye(name).getAttribute("aria-pressed")).toBe("true"),
    );
  }
  act(() =>
    useDev.setPath("live.hidden", (h) => [
      ...h,
      { hash: "9", actor: "Obj_FakeElse", label: null, map: "FakeLake_Child" },
    ]),
  );
  fireEvent.click(all);
  await vi.waitFor(() => expect(useDev.getPath("live.hidden")).toEqual([]));
  expect(devHide).toHaveBeenLastCalledWith(["1", "2"], false);
  expect(eye("Obj_FakeRock").getAttribute("aria-pressed")).toBe("false");
});

test("the search finds a placement by name, decimal hash or hex hash", async () => {
  render(actorsTab);
  await ready();
  const search = screen.getByRole("textbox", { name: "Search actors" });
  fireEvent.change(search, { target: { value: "ivy" } });
  expect(await rows()).toEqual([
    "Land_FakeIvyFakeIvy_0003.3 m",
    "Land_FakeIvy#24.0 m",
  ]);
  // 4711 is 0x1267.
  for (const query of ["4711", "0x1267", "#0000000000001267", "1267"]) {
    fireEvent.change(search, { target: { value: query } });
    expect(await rows()).toEqual(["Obj_FakeAway8.0 m"]);
  }
});

test("the sort menu orders by distance, name or visibility, and keeps it", async () => {
  render(actorsTab);
  await ready();
  fireEvent.click(eye("Land_FakeIvy #2"));
  await vi.waitFor(() =>
    expect(eye("Land_FakeIvy #2").getAttribute("aria-pressed")).toBe("true"),
  );
  const pick = async (label: string) => {
    fireEvent.pointerDown(screen.getByRole("button", { name: /^Sort:/ }), {
      button: 0,
      ctrlKey: false,
    });
    fireEvent.click(await screen.findByRole("menuitemradio", { name: label }));
  };
  await pick("A–Z");
  expect((await rows()).slice(0, 2)).toEqual([
    "Land_FakeIvy#24.0 m",
    "Land_FakeIvyFakeIvy_0003.3 m",
  ]);
  await pick("Visibility");
  expect(await rows()).toEqual([
    "Land_FakeIvy#24.0 m",
    "Obj_FakeRock1.5 m",
    "Land_FakeIvyFakeIvy_0003.3 m",
    "Npc_FakeWaiting6.0 m",
    "Obj_FakeAway8.0 m",
  ]);
  expect(useUi.getPath("dev.actors.sort")).toBe("visibility");
});

test("after a map load it hides the map's listed actors again, retrying ones not made yet", async () => {
  vi.useFakeTimers();
  useDev.setPath("live.hidden", [
    { hash: "1", actor: "Obj_FakeRock", label: null, map: "FakeHill_Child" },
    { hash: "3", actor: "Land_FakeIvy", label: null, map: "FakeHill_Child" },
    { hash: "9", actor: "Obj_FakeElse", label: null, map: "FakeLake_Child" },
  ]);
  world.live = new Set(["1"]);
  onMap("FakeHill_Child", true);
  render(actorsTab);
  await vi.advanceTimersByTimeAsync(0);
  expect(devHide).not.toHaveBeenCalled();

  onMap("FakeHill_Child");
  await vi.advanceTimersByTimeAsync(0);
  // The read hides what it lists, the re-hide tries what's left.
  expect(devHide.mock.calls).toEqual([
    [["1", "3"], true],
    [["3"], true],
  ]);

  world.live.add("3");
  await vi.advanceTimersByTimeAsync(RETRY_MS);
  expect(devHide).toHaveBeenLastCalledWith(["3"], true);
  await vi.advanceTimersByTimeAsync(RETRY_MS * 5);
  expect(devHide).toHaveBeenCalledTimes(3);
  expect(eye("Obj_FakeRock").getAttribute("aria-pressed")).toBe("true");
  expect(eye("Land_FakeIvy #2").getAttribute("aria-pressed")).toBe("true");
});

test("a read hides again a listed actor made again with no map load", async () => {
  render(actorsTab);
  await ready();
  fireEvent.click(eye("Obj_FakeRock"));
  await vi.waitFor(() =>
    expect(eye("Obj_FakeRock").getAttribute("aria-pressed")).toBe("true"),
  );
  // Link walks out of the room and back in: the rock is made again, shown.
  devHide.mockClear();
  fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
  await vi.waitFor(() => expect(devHide).toHaveBeenCalledWith(["1"], true));
  expect(eye("Obj_FakeRock").getAttribute("aria-pressed")).toBe("true");
  expect(eye("Land_FakeIvy #2").getAttribute("aria-pressed")).toBe("false");
});

test("a re-hide gives up after its retries and stops once Link leaves", async () => {
  vi.useFakeTimers();
  useDev.setPath("live.hidden", [
    { hash: "7", actor: "Obj_FakeLate", label: null, map: "FakeHill_Child" },
  ]);
  render(actorsTab);
  await vi.advanceTimersByTimeAsync(RETRY_MS * 10);
  expect(devHide).toHaveBeenCalledTimes(5);

  devHide.mockClear();
  onMap("FakeLake_Child");
  await vi.advanceTimersByTimeAsync(0);
  onMap("FakeHill_Child");
  await vi.advanceTimersByTimeAsync(0);
  expect(devHide).toHaveBeenCalledTimes(1);
  onMap("FakeLake_Child");
  await vi.advanceTimersByTimeAsync(RETRY_MS * 10);
  expect(devHide).toHaveBeenCalledTimes(1);
  // It stays listed for the next load of its map.
  expect(useDev.getPath("live.hidden")).toHaveLength(1);
});

test("the list opens with no distances, in A–Z, until Refresh reads where Link stands", async () => {
  render(actorsTab);
  await vi.waitFor(() =>
    expect(eye("Obj_FakeRock").hasAttribute("disabled")).toBe(false),
  );
  expect(devLink).not.toHaveBeenCalled();
  expect((await rows())[0]).toBe("Land_FakeIvy#2");
  expect(screen.queryByText(/ m$/)).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
  expect(await screen.findByText("1.5 m")).toBeTruthy();
  expect(devLink).toHaveBeenCalledTimes(1);
  expect((await rows())[0]).toBe("Obj_FakeRock1.5 m");
});

test("Follow reads the actors and Link again every few seconds, only while on, and keeps it", async () => {
  vi.useFakeTimers();
  render(actorsTab);
  await vi.advanceTimersByTimeAsync(FOLLOW_MS * 3);
  expect(devNearby).toHaveBeenCalledTimes(1);
  expect(devLink).not.toHaveBeenCalled();

  fireEvent.click(screen.getByRole("switch", { name: "Follow" }));
  expect(useUi.getPath("dev.actors.follow")).toBe(true);
  await vi.advanceTimersByTimeAsync(FOLLOW_MS * 3);
  expect(devNearby).toHaveBeenCalledTimes(4);
  expect(devLink.mock.calls.length).toBeGreaterThanOrEqual(4);

  fireEvent.click(screen.getByRole("switch", { name: "Follow" }));
  const links = devLink.mock.calls.length;
  await vi.advanceTimersByTimeAsync(FOLLOW_MS * 3);
  expect(devNearby).toHaveBeenCalledTimes(4);
  expect(devLink).toHaveBeenCalledTimes(links);
});

test("a read the game answered before a show can't undo it", async () => {
  render(actorsTab);
  await ready();
  fireEvent.click(eye("Obj_FakeRock"));
  await vi.waitFor(() =>
    expect(eye("Obj_FakeRock").getAttribute("aria-pressed")).toBe("true"),
  );
  let answer = (_: Result<DevNear[]>) => {};
  devNearby.mockImplementationOnce(
    () => new Promise((done) => (answer = done)),
  );
  const stale = world.list.map((n) =>
    n.hash === "1" ? { ...n, hidden: "ours" as const } : n,
  );
  fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
  fireEvent.click(eye("Obj_FakeRock"));
  await vi.waitFor(() =>
    expect(eye("Obj_FakeRock").getAttribute("aria-pressed")).toBe("false"),
  );
  await act(async () => answer({ status: "ok", data: stale }));
  expect(eye("Obj_FakeRock").getAttribute("aria-pressed")).toBe("false");
});

test("a row's name warps beside it at the side picked", async () => {
  render(actorsTab);
  await ready();
  fireEvent.click(
    screen.getByRole("button", { name: "Warp beside Land_FakeIvy #2" }),
  );
  expect(devWarp).toHaveBeenCalledWith("3", "auto");
  expect((await screen.findByRole("status")).textContent).toBe(
    "warped beside 3 auto",
  );
});

test("a row's star stars it, listing it under Starred", async () => {
  render(actorsTab);
  await ready();
  fireEvent.click(screen.getByRole("button", { name: "Star Obj_FakeRock" }));
  expect(useUi.getPath("dev.stars.actors")).toEqual(["1"]);
  expect(
    within(
      await screen.findByRole("list", { name: "Starred actors" }),
    ).getByText("Obj_FakeRock"),
  ).toBeTruthy();
});
