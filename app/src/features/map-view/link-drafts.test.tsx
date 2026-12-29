import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type {
  DevDrafts,
  DevFetchDraft,
  DevLinkDraft,
  DevLogic,
  DevRoom,
} from "@/bindings";
import { OFF } from "@/features/map-view/dev-view";
import { keep, state } from "@/features/map-view/fixture";
import { linesOf, openLinkDrafts } from "@/features/map-view/link-drafts";
import { LinkDraftsCard } from "@/features/map-view/link-drafts-card";
import { LinkDraftsLayer } from "@/features/map-view/link-drafts-layer";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { toast, toasts } from "@/lib/toast";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";
import { onBothMaps } from "@/test/both-maps";
import { found } from "@/test/map-points";
import { OnMap } from "@/test/on-map";

const calls = vi.hoisted(() => ({
  rooms: vi.fn(),
  find: vi.fn(),
  stop: vi.fn(),
  save: vi.fn(),
  covered: vi.fn(),
}));

vi.mock("@/bindings", () => ({
  commands: {
    devMapRooms: calls.rooms,
    mapLinkDrafts: calls.find,
    mapDraftsStop: calls.stop,
    devSaveDrafts: calls.save,
    devCoveredDrafts: calls.covered,
    devRuleWords: async () => ({ status: "ok", data: [] }),
    devRuleCheck: async () => ({ status: "ok", data: null }),
  },
}));

const ok = (data: unknown) => ({ status: "ok", data });

const zone = (part: string, x: number) =>
  ({
    room: 3,
    part,
    part_name: `Fake ${part}`,
    leaf: "fake-room",
    place: "Fake place",
    outline: [
      [
        [x, 0],
        [x + 40, 0],
        [x + 40, 40],
        [x, 40],
      ],
    ],
    heights: [[1, 1, 1, 1]],
    floor: "1F",
    label: [x + 20, 20],
    checks: [],
    rules: [],
    exits: [],
    drawn: true,
  }) as unknown as DevRoom;

const draft = (from: string, to: string, needs = "always"): DevLinkDraft => ({
  at: { leaf: "fake-room", from, to: 3, to_part: to, via: "jump" },
  room: 3,
  needs,
  why: `Drafted: ${from} to ${to}`,
  ends: [
    [35, 20],
    [55, 20],
  ],
  heights: [1, 1],
  kept: false,
});

/** A check fetched from zone `part`. */
const fetched = (part: string, over: Partial<DevFetchDraft> = {}) => ({
  leaf: "fake-room",
  room: 3,
  part,
  hash: "77",
  name: "Fake Perch",
  needs: "longshot",
  why: "Drafted: 14.7 m from his hand",
  own: "always",
  far: 14.7,
  ends: [
    [20, 20],
    [130, 20],
  ] as DevFetchDraft["ends"],
  heights: [1, 9] as DevFetchDraft["heights"],
  kept: false,
  ...over,
});

const only = (links: DevLinkDraft[]): DevDrafts => ({ links, checks: [] });

/** Has the links that `covered` picks covered, and no check. */
const covers = (covered: (d: DevLinkDraft, all: DevDrafts) => boolean) =>
  calls.covered.mockImplementation(async (all: DevDrafts) =>
    ok({
      links: all.links.map((d) => covered(d, all)),
      checks: all.checks.map(() => false),
    }),
  );

const level = { area: "FakeKeep", age: 0 as const, floor: "1F" };
const both = [draft("b", "c"), draft("c", "b"), draft("c", "d", "bow")];

let version = 1900;

/** The card, out, beside a map of zones `b`, `c` and `d`. */
async function show() {
  version += 1;
  const dev = { ...OFF, on: true, logic: { version } as DevLogic };
  const panel = createPanel({ state: state(), level, dev });
  openLinkDrafts("FakeKeep");
  render(
    <PanelContext value={panel}>
      <LinkDraftsCard />
      <OnMap>
        <LinkDraftsLayer area={keep()} level={level} r={1} />
      </OnMap>
    </PanelContext>,
  );
  await act(async () => {});
}

const click = (name: string) =>
  fireEvent.click(screen.getByRole("button", { name }));
const rows = () =>
  screen.queryAllByRole("listitem").map((el) => el.textContent ?? "");
const arrows = () => document.querySelectorAll("[data-link-draft]").length;

/** Finds the drafts, and waits for their rows. */
async function find() {
  click("Draft");
  await waitFor(() => expect(rows()).not.toHaveLength(0));
}

beforeEach(() => {
  calls.rooms.mockResolvedValue(
    ok({ rooms: [zone("b", 0), zone("c", 50), zone("d", 100)], links: [] }),
  );
  calls.find.mockResolvedValue(ok(only(both)));
  calls.stop.mockResolvedValue(null);
  covers(() => false);
  calls.save.mockImplementation(async () => ok({ edit: 1, version }));
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  for (const t of toasts()) toast.dismiss(t.id);
  useShell.setPath("pages", undefined);
  useChecks.setPath("picked", null);
  useUi.setPath("mapPaint.jumps", 100);
});

test("a way and the way back are one where they ask the same", () => {
  const lines = linesOf(only([...both, draft("d", "c")]));
  expect(lines.map((l) => l.keys)).toEqual([
    ["3:b>3:c", "3:c>3:b"],
    ["3:c>3:d"],
    ["3:d>3:c"],
  ]);
});

onBothMaps(() => {
  test("each draft has a row and an arrow, and a click on either picks it", async () => {
    await show();
    await find();
    expect(rows()[0]).toContain("Fake b ↔ Fake c");
    expect(rows()[1]).toContain("Fake c → Fake d");
    expect(arrows()).toBe(2);
    fireEvent.click(found('[data-link-draft="3:c>3:d"]'));
    expect(rows()[1]).toContain("Drafted: c to d");
    fireEvent.click(found('[data-link-draft="3:c>3:d"]'));
    expect(rows()[1]).not.toContain("Drafted: c to d");
  });
});

test("Save all saves those left, as they were changed", async () => {
  await show();
  await find();
  click("Drop Fake c → Fake d");
  expect(rows()).toHaveLength(1);
  fireEvent.click(found('[data-link-draft="3:b>3:c"]'));
  fireEvent.change(
    screen.getByRole("textbox", { name: "Needs of Fake b ↔ Fake c" }),
    { target: { value: "bow" } },
  );
  click("Save all");
  await waitFor(() => expect(calls.save).toHaveBeenCalled());
  expect(calls.save.mock.calls[0]?.[0]).toEqual(
    only([
      { ...draft("b", "c", "bow"), kept: true },
      { ...draft("c", "b", "bow"), kept: true },
    ]),
  );
  await waitFor(() =>
    expect(toasts()[0]?.text).toBe("Saved 2 links to review"),
  );
  expect(useShell.getState().pages?.linkDrafts).toBeUndefined();
  // What's saved is listed to review.
  await waitFor(() =>
    expect(useChecks.getState().picked).toBe("guesses:FakeKeep#none"),
  );
});

test("a draft the rest cover is left out until one it leaned on goes", async () => {
  covers((d, all) => d.at.to_part === "d" && all.links.length === 3);
  await show();
  await find();
  expect(rows()).toHaveLength(1);
  expect(arrows()).toBe(1);
  expect(screen.getByText(/^1 more left out/)).toBeTruthy();
  click("Drop Fake b ↔ Fake c");
  await waitFor(() => expect(rows()[0]).toContain("Fake c → Fake d"));
  expect(screen.queryByText(/more left out/)).toBeNull();
});

test("Save all asks again what's covered, for a change just made", async () => {
  await show();
  await find();
  covers((d) => d.at.to_part === "d");
  click("Save all");
  await waitFor(() => expect(calls.save).toHaveBeenCalled());
  expect(calls.save.mock.calls[0]?.[0]).toEqual(only(both.slice(0, 2)));
});

test("a check Link fetches has a row and an arrow, and saves with the links", async () => {
  const drafts = { links: both.slice(2), checks: [fetched("b")] };
  calls.find.mockResolvedValue(ok(drafts));
  await show();
  await find();
  expect(rows()[1]).toContain("Fake b → Fake Perch");
  expect(rows()[1]).toContain("longshot");
  expect(screen.getByText("1 link and 1 check")).toBeTruthy();
  fireEvent.click(found('[data-link-draft="3:b>check:77"]'));
  expect(rows()[1]).toContain("14.7 m from his hand");
  fireEvent.change(
    screen.getByRole("textbox", { name: "Needs of Fake b → Fake Perch" }),
    { target: { value: "fetch" } },
  );
  click("Save all");
  await waitFor(() => expect(calls.save).toHaveBeenCalled());
  expect(calls.save.mock.calls[0]?.[0]).toEqual({
    links: drafts.links,
    checks: [fetched("b", { needs: "fetch", kept: true })],
  });
  await waitFor(() =>
    expect(toasts()[0]?.text).toBe("Saved 1 link and 1 check to review"),
  );
});

test("a drafted check goes once its zone has it", async () => {
  const rules = [{ hash: "77" }] as DevRoom["rules"];
  calls.rooms.mockResolvedValue(
    ok({ rooms: [{ ...zone("b", 0), rules }, zone("c", 50)], links: [] }),
  );
  const checks = [fetched("b"), fetched("c")];
  calls.find.mockResolvedValue(ok({ links: [], checks }));
  await show();
  await find();
  expect(rows()).toHaveLength(1);
  expect(rows()[0]).toContain("Fake c → Fake Perch");
});

test("an exit that no link or draft leads to is listed, and opens its zone", async () => {
  const leave = (part: string, x: number) => ({
    ...zone(part, x),
    exits: [{ hash: x, name: `Fake exit ${part}`, to: "FakeField_Child" }],
  });
  calls.rooms.mockResolvedValue(
    ok({ rooms: [leave("b", 0), zone("c", 50), leave("d", 100)], links: [] }),
  );
  await show();
  expect(screen.queryByText("No link leads to")).toBeNull();
  await find();
  expect(screen.queryByText("No link leads to")).toBeNull();
  click("Drop Fake c → Fake d");
  click("Fake d: the exit to Fake Field");
  expect(useChecks.getState().picked).toBe("room:FakeKeep#3:d");
});

test("a draft goes once its zones have a link", async () => {
  const linked = { from_room: 3, from: "c", to: 3, to_part: "d" };
  calls.rooms.mockResolvedValue(
    ok({
      rooms: [zone("b", 0), zone("c", 50), zone("d", 100)],
      links: [linked],
    }),
  );
  await show();
  await find();
  expect(rows()).toHaveLength(1);
});

test("it looks for the jumps picked, and Stop or Escape stops it", async () => {
  useUi.setPath("mapPaint.jumps", 85);
  calls.find.mockReturnValue(new Promise(() => {}));
  await show();
  click("Draft");
  await waitFor(() => expect(calls.find).toHaveBeenCalledTimes(1));
  const [area, , jumps, id] = calls.find.mock.calls[0] ?? [];
  expect([area, jumps]).toEqual(["FakeKeep", 85]);
  click("Stop");
  await waitFor(() => expect(calls.stop).toHaveBeenCalledWith(id));
  click("Draft");
  await waitFor(() => expect(calls.find).toHaveBeenCalledTimes(2));
  fireEvent.keyDown(window, { key: "Escape" });
  await waitFor(() => expect(calls.stop).toHaveBeenCalledTimes(2));
  expect(screen.queryByRole("region", { name: "Draft links" })).toBeNull();
});

test("a search that fails says why", async () => {
  calls.find.mockResolvedValue({ status: "error", error: "Fake reason" });
  await show();
  click("Draft");
  await waitFor(() => expect(toasts()[0]?.text).toContain("Fake reason"));
  expect(screen.getByRole("button", { name: "Draft" })).toBeTruthy();
});
