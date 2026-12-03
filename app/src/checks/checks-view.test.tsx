import { openUrl } from "@tauri-apps/plugin-opener";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type {
  ChecksEvent,
  ChecksState,
  Details,
  DoorRow,
  DoorsEvent,
  Mark,
  RoomHintsEvent,
  StandingEvent,
} from "@/bindings";
import { ChecksView } from "@/checks/checks-view";
import { row } from "@/checks/fixture";
import { tickedAt } from "@/lib/format";
import { init, useChecks } from "@/stores/checks";
import { label } from "@/stores/live";
import { useSeeds } from "@/stores/seeds";
import { useUi } from "@/stores/ui";
import { useUpdate } from "@/stores/update";
import { summary } from "@/test/fixtures";

interface Ok {
  status: "ok";
  data: unknown;
}

const ok = (data: unknown): Promise<Ok> =>
  Promise.resolve({ status: "ok", data });

/** The seed's checks every test starts from. */
const fresh = (): ChecksState => ({
  id: 7,
  rows: [
    row("1", "Kokiri Forest", "Front left"),
    row("2", "Kokiri Forest", "Back left", { checked: true, flag: 2 }),
    row("3", "Kokiri Forest", "Grotto", { flag: null, tracked: false }),
  ],
  doors: [],
  start: [],
  stones: [],
  elsewhere: [],
});

const backend = {
  listener: undefined as ((e: { payload: ChecksEvent }) => void) | undefined,
  doorsListener: undefined as
    | ((e: { payload: DoorsEvent }) => void)
    | undefined,
  standingListener: undefined as
    | ((e: { payload: StandingEvent }) => void)
    | undefined,
  hintsListener: undefined as
    | ((e: { payload: RoomHintsEvent }) => void)
    | undefined,
  state: fresh(),
  details: { needs: [], missing: [], ways_in: [] } as Details,
  send(payload: ChecksEvent) {
    act(() => backend.listener?.({ payload }));
  },
  stand(payload: StandingEvent) {
    act(() => backend.standingListener?.({ payload }));
  },
  hint(payload: RoomHintsEvent) {
    act(() => backend.hintsListener?.({ payload }));
  },
};

const checksDetails = vi.fn((_hash: string) => ok(backend.details));

const checksState = vi.fn(() => ok(backend.state));

const checksMark = vi.fn(
  (
    _id: number,
    _hash: string,
    _mark: Mark | null,
  ): Promise<
    { status: "ok"; data: null } | { status: "error"; error: string }
  > => Promise.resolve({ status: "ok", data: null }),
);

const checksPick = vi.fn(
  (_id: number, _door: string, _dungeon: string | null) =>
    Promise.resolve({ status: "ok", data: null }),
);

const liveLabel = vi.fn((_hash: number, _label: string) =>
  Promise.resolve({ status: "ok", data: null }),
);

vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));

vi.mock("@/bindings", () => ({
  events: {
    checksEvent: {
      listen: (cb: (e: { payload: ChecksEvent }) => void) => {
        backend.listener = cb;
        return Promise.resolve(() => {});
      },
    },
    doorsEvent: {
      listen: (cb: (e: { payload: DoorsEvent }) => void) => {
        backend.doorsListener = cb;
        return Promise.resolve(() => {});
      },
    },
    standingEvent: {
      listen: (cb: (e: { payload: StandingEvent }) => void) => {
        backend.standingListener = cb;
        return Promise.resolve(() => {});
      },
    },
    roomHintsEvent: {
      listen: (cb: (e: { payload: RoomHintsEvent }) => void) => {
        backend.hintsListener = cb;
        return Promise.resolve(() => {});
      },
    },
    stoneReadEvent: { listen: () => Promise.resolve(() => {}) },
  },
  commands: {
    checksState: () => checksState(),
    checksMark: (id: number, hash: string, mark: Mark | null) =>
      checksMark(id, hash, mark),
    checksPick: (id: number, door: string, dungeon: string | null) =>
      checksPick(id, door, dungeon),
    liveLabel: (hash: number, label: string) => liveLabel(hash, label),
    checksDetails: (hash: string) => checksDetails(hash),
  },
}));

/** A missing song, as standing words it. */
/** A check one item away: the song. */
const oneAway = { needs: { items: ["Item_FakeSong"] } };
/** A check two items away: the song and the boots. */
const twoAway = { needs: { items: ["Item_FakeSong", "Item_FakeBoots"] } };

const song = {
  text: "Item_FakeSong",
  met: false,
  items: ["Item_FakeSong"],
  more: null,
};

afterEach(() => {
  cleanup();
  backend.state = fresh();
  backend.details = { needs: [], missing: [], ways_in: [] };
  useChecks.setPath("picked", null);
  useUi.setPath("checks.spoilers", false);
});

const openMenu = async (name: string) =>
  fireEvent.pointerDown(await screen.findByLabelText(`Mark ${name}`), {
    button: 0,
    ctrlKey: false,
  });

async function show() {
  await act(init);
  render(<ChecksView />);
}

test("the table names its columns", async () => {
  await show();
  await screen.findByText("Kokiri Forest");
  const names = screen
    .getAllByRole("columnheader")
    .map((h) => h.textContent)
    .slice(0, 5);
  expect(names).toEqual(["Done", "Name", "Contents", "Note", "Actions"]);
});

test("items stay hidden until checked, and a flip shows them", async () => {
  await show();
  await screen.findByText("Kokiri Forest");
  expect(screen.getByText("1/3")).toBeTruthy();
  expect(screen.getByText("Item in Back left")).toBeTruthy();
  expect(screen.queryByText("Item in Front left")).toBeNull();
  backend.send({ hash: "1", checked: true, by: null, ticked: 9 });
  expect(screen.getByText("Item in Front left")).toBeTruthy();
  expect(screen.getByText("2/3")).toBeTruthy();
});

test("only a check with no flag at all reads as untracked", async () => {
  backend.state.rows = [
    row("3", "Kokiri Forest", "Grotto", { flag: null, tracked: false }),
    // Ticked by its per-placement key: no Bool, but tracked.
    row("4", "Kokiri Forest", "Heart Piece", { flag: null }),
  ];
  await show();
  await screen.findByText("Kokiri Forest");
  expect(screen.getAllByText("untracked")).toHaveLength(1);
  expect(screen.getAllByText("hidden")).toHaveLength(1);
});

test("a check the opening gives says so in its note", async () => {
  const given = row("1", "Kokiri Forest", "Front left");
  backend.state.rows = [{ ...given, spot: { ...given.spot, given: true } }];
  await show();
  expect(await screen.findByText("Given at Start")).toBeTruthy();
});

test("the filter shows what's left, then only marked checks", async () => {
  await show();
  await screen.findByText("Kokiri Forest");
  const remaining = screen.getByRole("button", { name: "Remaining" });
  fireEvent.click(remaining);
  expect(remaining.getAttribute("aria-pressed")).toBe("true");
  expect(screen.queryByText("Back left")).toBeNull();
  expect(screen.getByText("Front left")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Marked" }));
  expect(screen.queryByText("Kokiri Forest")).toBeNull();
});

test("a note is saved on the seed and shown", async () => {
  await show();
  await openMenu("Front left");
  fireEvent.click(await screen.findByText("Note…"));
  fireEvent.change(await screen.findByLabelText("Note"), {
    target: { value: " behind the bed " },
  });
  fireEvent.click(screen.getByText("Save"));
  const note = { kind: "Note", text: "behind the bed" };
  await waitFor(() => expect(checksMark).toHaveBeenCalledWith(7, "1", note));
  expect(await screen.findByText("behind the bed")).toBeTruthy();
});

test("renaming labels the check's flag and the label wins", async () => {
  await show();
  await openMenu("Front left");
  fireEvent.click(await screen.findByText("Rename…"));
  fireEvent.change(await screen.findByLabelText("Name"), {
    target: { value: "By the door " },
  });
  fireEvent.click(screen.getByText("Save"));
  await waitFor(() => expect(liveLabel).toHaveBeenCalledWith(1, "By the door"));
  expect(await screen.findByText("By the door")).toBeTruthy();
});

test("a check with no known flag can't be renamed", async () => {
  await show();
  await openMenu("Grotto");
  await screen.findByText("Note…");
  expect(screen.queryByText("Rename…")).toBeNull();
});

test("the filter and search are still set after leaving the tab", async () => {
  await show();
  fireEvent.click(await screen.findByRole("button", { name: "Remaining" }));
  fireEvent.change(screen.getByPlaceholderText("Filter checks"), {
    target: { value: "front" },
  });
  cleanup();
  render(<ChecksView />);
  expect(
    screen
      .getByRole("button", { name: "Remaining" })
      .getAttribute("aria-pressed"),
  ).toBe("true");
  expect(
    (screen.getByPlaceholderText("Filter checks") as HTMLInputElement).value,
  ).toBe("front");
  expect(useUi.getState().checks).toEqual({
    query: "front",
    filter: "remaining",
    spoilers: false,
  });
});

test("a new seed loads its checks, keeping the old ones until they come", async () => {
  await show();
  await screen.findByText("Front left");
  let send = (_: Ok) => {};
  checksState.mockReturnValueOnce(
    new Promise((resolve) => {
      send = resolve;
    }),
  );
  act(() => useSeeds.setPath("history.installed", summary({ id: 8 })));
  expect(checksState).toHaveBeenCalledTimes(2);
  expect(screen.getByText("Front left")).toBeTruthy();
  await act(async () =>
    send({
      status: "ok",
      data: {
        id: 8,
        rows: [row("9", "Lost Woods", "Skull kid")],
        doors: [],
        stones: [],
        elsewhere: [],
      },
    }),
  );
  expect(screen.getByText("Skull kid")).toBeTruthy();
  expect(screen.queryByText("Front left")).toBeNull();
});

test("a label set in Live renames the check too", async () => {
  await show();
  await screen.findByText("Front left");
  await act(() => label(1, "By the door "));
  expect(liveLabel).toHaveBeenCalledWith(1, "By the door ");
  expect(screen.getByText("By the door")).toBeTruthy();
});

test("a mark that fails says why in its own row", async () => {
  await show();
  checksMark.mockResolvedValueOnce({ status: "error", error: "Disk full" });
  await openMenu("Front left");
  fireEvent.click(await screen.findByText("Skip"));
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toBe("Disk full");
  expect(alert.closest("tr")?.textContent).toContain("Front left");
});

test("a note being typed stays open when its check ticks out of the filter", async () => {
  await show();
  await screen.findByText("Kokiri Forest");
  fireEvent.click(screen.getByRole("button", { name: "Remaining" }));
  await openMenu("Front left");
  fireEvent.click(await screen.findByText("Note…"));
  fireEvent.change(await screen.findByLabelText("Note"), {
    target: { value: "under the sign" },
  });
  backend.send({ hash: "1", checked: true, by: null, ticked: 9 });
  expect(screen.queryByText("Front left")).toBeNull();
  expect((screen.getByLabelText("Note") as HTMLInputElement).value).toBe(
    "under the sign",
  );
});

/** A shuffled door for tests, hidden and unpicked unless `patch` says. */
const door = (
  id: string,
  vanilla: string,
  patch: Partial<DoorRow> = {},
): DoorRow => ({
  id,
  name: `FakeArea, ${vanilla} door`,
  vanilla,
  label: vanilla,
  kind: "dungeon",
  found: null,
  behind: id,
  pick: null,
  ...patch,
});

test("doors show ? until found, a pick until then, and found over a pick", async () => {
  backend.state = {
    ...backend.state,
    doors: [
      door("deku-tree", "Deku Tree"),
      door("fire-temple", "Fire Temple", { pick: "deku-tree" }),
    ],
  };
  await show();
  expect(await screen.findByText("Dungeon Entrances")).toBeTruthy();
  expect(screen.getByText("0/2")).toBeTruthy();
  expect(screen.getByText("?")).toBeTruthy();
  // The pick names its dungeon by its vanilla door.
  const rows = screen.getAllByRole("row");
  expect(
    rows.some((r) => r.textContent?.includes("Fire Temple doorDeku Tree")),
  ).toBe(true);
  act(() =>
    backend.doorsListener?.({
      payload: {
        doors: [
          door("deku-tree", "Deku Tree", { found: "fire-temple" }),
          door("fire-temple", "Fire Temple", { pick: "deku-tree" }),
        ],
      },
    }),
  );
  expect(await screen.findByText("1/2")).toBeTruthy();
  expect(screen.queryByText("?")).toBeNull();
  expect(screen.queryByLabelText("Pick FakeArea, Deku Tree door")).toBeNull();
});

test("a pick is saved on the seed and shown", async () => {
  backend.state = {
    ...backend.state,
    doors: [door("deku-tree", "Deku Tree"), door("fire-temple", "Fire Temple")],
  };
  await show();
  fireEvent.pointerDown(
    await screen.findByLabelText("Pick FakeArea, Deku Tree door"),
    { button: 0, ctrlKey: false },
  );
  fireEvent.click(await screen.findByRole("menuitem", { name: "Fire Temple" }));
  await waitFor(() =>
    expect(checksPick).toHaveBeenCalledWith(7, "deku-tree", "fire-temple"),
  );
  await waitFor(() => expect(screen.getAllByText("?")).toHaveLength(1));
});

test("each kind of way gets its own group, and picks offer each kind", async () => {
  backend.state = {
    ...backend.state,
    doors: [
      door("deku-tree", "Deku Tree"),
      door("fake-a>fake-b", "FakeB", {
        kind: "overworld",
        label: "FakeB from FakeA",
      }),
    ],
  };
  await show();
  expect(await screen.findByText("Dungeon Entrances")).toBeTruthy();
  expect(screen.getByText("Overworld Entrances")).toBeTruthy();
  fireEvent.pointerDown(
    screen.getByLabelText("Pick FakeArea, Deku Tree door"),
    { button: 0, ctrlKey: false },
  );
  expect(
    await screen.findByText("Overworld Entrances", {
      selector: "[role=menuitem]",
    }),
  ).toBeTruthy();
});

// Last, since it leaves the store without a seed.
test("with no seed installed, it points to Play", async () => {
  useChecks.setState({ loaded: true, id: null });
  useUi.setPath("tab", "Checks");
  render(<ChecksView />);
  expect(screen.getByText("No seed is installed")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Go to Play" }));
  expect(useUi.getState().tab).toBe("Play");
});

test("each check reads Available or Needs N items, never Unavailable", async () => {
  backend.state.rows = [
    row("1", "Kokiri Forest", "Open", { status: "in_logic" }),
    row("2", "Kokiri Forest", "Locked", { status: twoAway }),
    row("3", "Kokiri Forest", "Shut", { status: oneAway }),
    row("4", "Kokiri Forest", "Got", { status: "done", checked: true }),
    row("5", "Kokiri Forest", "Unasked"),
  ];
  await show();
  await screen.findByText("Kokiri Forest");
  for (const name of ["Available", "Needs 2 items", "Needs 1 item", "Done"])
    expect(screen.getByLabelText(name)).toBeTruthy();
  for (const gone of ["Unavailable", "Never available"])
    expect(screen.queryByLabelText(gone)).toBeNull();
  expect(screen.getByText("1 available")).toBeTruthy();
});

test("a Needs check's detail lists the items to find", async () => {
  backend.state.rows = [
    row("1", "Kokiri Forest", "Locked", { status: twoAway }),
    row("2", "Kokiri Forest", "Stump", {
      spot: {
        ...row("2", "Kokiri Forest", "Stump").spot,
        item: "Item_FakeSong",
        item_name: "Song of Storms",
      },
    }),
    row("3", "Kokiri Forest", "Ledge", {
      spot: {
        ...row("3", "Kokiri Forest", "Ledge").spot,
        item: "Item_FakeBoots",
        item_name: "Hover Boots",
      },
    }),
  ];
  await show();
  fireEvent.click(await screen.findByRole("button", { name: "Locked" }));
  const detail = await screen.findByLabelText("Check detail");
  expect(detail.textContent).toContain("Needs 2 items");
  expect(detail.textContent).toContain("To find: Song of StormsHover Boots");
  expect(detail.textContent).not.toMatch(/Unavailable|Never available/);
});

test("logic's changes move a check in and out of the Available filter", async () => {
  backend.state.rows = [
    row("1", "Kokiri Forest", "Open", { status: "in_logic" }),
    row("2", "Kokiri Forest", "Locked", { status: oneAway }),
  ];
  await show();
  await screen.findByText("Kokiri Forest");
  fireEvent.click(screen.getByRole("button", { name: "Available" }));
  expect(screen.getByText("Open")).toBeTruthy();
  expect(screen.queryByText("Locked")).toBeNull();
  backend.stand({ statuses: [{ hash: "2", status: "in_logic" }] });
  expect(screen.getByText("Locked")).toBeTruthy();
  expect(screen.getByText("2 available")).toBeTruthy();
});

test("a check only one age can get wears its badge", async () => {
  backend.state.rows = [
    row("1", "Kokiri Forest", "Crawlspace", { age: "Child" }),
    row("2", "Kokiri Forest", "Ledge", { age: "Adult" }),
  ];
  await show();
  await screen.findByText("Kokiri Forest");
  expect(screen.getByText("Child only")).toBeTruthy();
  expect(screen.getByText("Adult only")).toBeTruthy();
  expect(screen.getByText("C")).toBeTruthy();
});

test("a check that needs the other age first says which, in place of its age", async () => {
  backend.state.rows = [
    row("1", "Kokiri Forest", "Ledge", { age: "Adult", first: "Child" }),
    row("2", "Kokiri Forest", "Crawlspace", { age: "Child", first: "Adult" }),
  ];
  await show();
  await screen.findByText("Kokiri Forest");
  expect(screen.getByText("C→A")).toBeTruthy();
  expect(screen.getByText("Child first, then adult")).toBeTruthy();
  expect(screen.getByText("A→C")).toBeTruthy();
  expect(screen.queryByText("Adult only")).toBeNull();
  expect(screen.queryByText("A")).toBeNull();
});

test("Got it in the menu marks a check got by hand", async () => {
  await show();
  await openMenu("Front left");
  fireEvent.click(await screen.findByText("Got it"));
  await waitFor(() =>
    expect(checksMark).toHaveBeenCalledWith(7, "1", { kind: "Got" }),
  );
});

test("the status icon toggles got by hand while the game hasn't ticked it", async () => {
  backend.state.rows = [
    row("1", "Kokiri Forest", "Front left"),
    row("2", "Kokiri Forest", "Back left", { checked: true }),
    row("3", "Kokiri Forest", "Grotto", {
      checked: true,
      by: "Hand",
      mark: { kind: "Got" },
    }),
  ];
  await show();
  await screen.findByText("Kokiri Forest");
  expect(screen.queryByRole("button", { name: "Got Back left" })).toBeNull();
  const got = screen.getByRole("button", { name: "Got Grotto" });
  expect(got.getAttribute("aria-pressed")).toBe("true");
  expect(screen.getByText("By hand")).toBeTruthy();
  fireEvent.click(got);
  await waitFor(() => expect(checksMark).toHaveBeenCalledWith(7, "3", null));
  const front = screen.getByRole("button", { name: "Got Front left" });
  expect(front.getAttribute("aria-pressed")).toBe("false");
  fireEvent.click(front);
  await waitFor(() =>
    expect(checksMark).toHaveBeenCalledWith(7, "1", { kind: "Got" }),
  );
});

test("a check got by hand says so once it ticks, and not once unticked", async () => {
  await show();
  await screen.findByText("Kokiri Forest");
  backend.send({ hash: "1", checked: true, by: "Hand", ticked: 9 });
  expect(screen.getByText("By hand")).toBeTruthy();
  backend.send({ hash: "1", checked: false, by: null, ticked: null });
  expect(screen.queryByText("By hand")).toBeNull();
});

test("the detail says when a check ticked", async () => {
  const at = Date.now() / 1000;
  backend.state.rows = [
    row("1", "Kokiri Forest", "Front left", { checked: true, ticked: at }),
  ];
  await show();
  fireEvent.click(await screen.findByRole("button", { name: "Front left" }));
  const detail = await screen.findByLabelText("Check detail");
  expect(detail.textContent).toContain(`Ticked ${tickedAt(at)}`);
});

test("Report a bug opens a filled-in issue naming the check", async () => {
  backend.state.rows = [
    row("1", "Kokiri Forest", "Front left", { status: oneAway }),
  ];
  backend.details = { needs: [song], missing: [song], ways_in: [] };
  await show();
  fireEvent.click(await screen.findByRole("button", { name: "Front left" }));
  useUpdate.setState({ current: "1.2.3" });
  fireEvent.click(await screen.findByRole("button", { name: "Report a bug" }));
  await waitFor(() => expect(openUrl).toHaveBeenCalled());
  const url = new URL(vi.mocked(openUrl).mock.calls[0]?.[0] ?? "");
  expect(url.origin + url.pathname).toBe(
    "https://github.com/TurtIeSocks/zootr-nx/issues/new",
  );
  expect(url.searchParams.get("title")).toBe("Check: Front left");
  const body = url.searchParams.get("body") ?? "";
  expect(body).toContain("Check: Front left");
  expect(body).toContain("Area: Kokiri Forest");
  expect(body).toContain("Hash: 1");
  expect(body).toContain("Lacks: Item_FakeSong");
  expect(body).toContain("App version: 1.2.3");
  expect(body).toContain("What happened:");
  expect(body).not.toMatch(/\/Users|\\|Item_B/);
});

test("the detail says what a check lacks, and spoilers add what it holds", async () => {
  const locked = row("1", "Kokiri Forest", "Grotto", {
    status: oneAway,
  });
  const giver = row("2", "Kokiri Forest", "Stump", { status: "in_logic" });
  backend.state.rows = [
    {
      ...locked,
      spot: {
        ...locked.spot,
        item_name: "Hover Boots",
        need: "Item_FakeSong",
        need_items: ["Item_FakeSong"],
      },
    },
    {
      ...giver,
      spot: {
        ...giver.spot,
        item: "Item_FakeSong",
        item_name: "Song of Storms",
        round: 3,
      },
    },
  ];
  backend.details = {
    needs: [],
    missing: [song],
    ways_in: [],
  };
  await show();
  fireEvent.click(await screen.findByRole("button", { name: "Grotto" }));
  const detail = await screen.findByLabelText("Check detail");
  await waitFor(() =>
    expect(detail.textContent).toContain("Missing: Song of Storms"),
  );
  expect(detail.textContent).toContain("Needs: Song of Storms");
  expect(detail.textContent).toContain("Needs 1 item");
  expect(detail.textContent).not.toContain("Unavailable");
  expect(detail.textContent).not.toContain("Holds");
  expect(detail.textContent).not.toContain("round 3");
  fireEvent.click(screen.getByLabelText("Spoilers"));
  expect(detail.textContent).toContain("Holds: Hover Boots");
  expect(detail.textContent).toContain(
    "Song of Storms (round 3, Kokiri Forest · Stump)",
  );
});

test("a rule in words marks what's met and says where what's missing is", async () => {
  backend.state.rows = [
    row("1", "Kokiri Forest", "Grotto", {
      status: oneAway,
      spot: {
        ...row("1", "Kokiri Forest", "Grotto").spot,
        need: "Item_FakeSong",
      },
    }),
    {
      ...row("2", "Kokiri Forest", "Stump"),
      spot: {
        ...row("2", "Kokiri Forest", "Stump").spot,
        item: "Item_FakeSong",
        item_name: "Song of Storms",
        round: 3,
      },
    },
  ];
  backend.details = {
    needs: [
      { ...song, text: "Fake Song", more: "Ocarina and Item_FakeSong" },
      { text: "Explosives", met: true, items: [], more: null },
    ],
    missing: [song],
    ways_in: [],
  };
  await show();
  fireEvent.click(await screen.findByRole("button", { name: "Grotto" }));
  const detail = await screen.findByLabelText("Check detail");
  await waitFor(() =>
    expect(detail.textContent).toContain("Needs: Fake SongExplosives"),
  );
  expect(within(detail).getAllByLabelText("met")).toHaveLength(1);
  expect(detail.textContent).toContain("Missing: Song of Storms");
  expect(detail.textContent).not.toContain("Where");
  fireEvent.click(screen.getByLabelText("Spoilers"));
  expect(detail.textContent).toContain(
    "Where: Song of Storms (round 3, Kokiri Forest · Stump)",
  );
});

test("an unreached check names its ways in", async () => {
  backend.state.rows = [
    row("1", "Kokiri Forest", "Grotto", { status: oneAway }),
  ];
  backend.details = {
    needs: [],
    missing: [],
    ways_in: [{ from: "lost-woods", to: "sacred-meadow", needs: "slingshot" }],
  };
  await show();
  fireEvent.click(await screen.findByRole("button", { name: "Grotto" }));
  const detail = await screen.findByLabelText("Check detail");
  await waitFor(() =>
    expect(detail.textContent).toContain("Ways in: from lost-woods: slingshot"),
  );
});

test("Missing goes when it says just what Needs says", async () => {
  backend.state.rows = [
    row("1", "Kokiri Forest", "Grotto", { status: oneAway }),
  ];
  const term = { text: "Fake Song", met: false, items: [], more: null };
  backend.details = { needs: [term], missing: [term], ways_in: [] };
  await show();
  fireEvent.click(await screen.findByRole("button", { name: "Grotto" }));
  const detail = await screen.findByLabelText("Check detail");
  await waitFor(() => expect(detail.textContent).toContain("Needs: Fake Song"));
  expect(detail.textContent).not.toContain("Missing");
});

test("a done check says what Link received from it, not its rule", async () => {
  backend.state.rows = [
    row("1", "Kokiri Forest", "Got", { status: "done", checked: true }),
  ];
  await show();
  fireEvent.click(await screen.findByRole("button", { name: "Got" }));
  const detail = await screen.findByLabelText("Check detail");
  expect(detail.textContent).toContain("Received: Item in Got");
  expect(detail.textContent).not.toContain("Needs");
});

test("the room's checks and hints show on their rows", async () => {
  await show();
  await screen.findByText("Kokiri Forest");
  backend.hint({
    hints: [{ hash: "1", item: "Hookshot", player: "Zelda" }],
    elsewhere: [],
  });
  expect(screen.getByText("AP hint")).toBeTruthy();
  expect(screen.getByText("Hinted: Hookshot for Zelda")).toBeTruthy();
  backend.send({ hash: "1", checked: true, by: "Room", ticked: 9 });
  expect(screen.getByText("Room")).toBeTruthy();
  expect(screen.queryByText("AP hint")).toBeNull();
  expect(screen.queryByText("Hinted: Hookshot for Zelda")).toBeNull();
});
