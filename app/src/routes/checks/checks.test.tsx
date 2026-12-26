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
  KnownEvent,
  Mark,
  MarkEvent,
  RoomHintsEvent,
  SeedSource,
  StandingEvent,
} from "@/bindings";
import { tickedAt } from "@/lib/format";
import { Checks } from "@/routes/checks/checks";
import { row } from "@/routes/checks/fixture";
import { init, useChecks } from "@/stores/checks";
import { label } from "@/stores/live";
import { ROUTE, useRoute } from "@/stores/route";
import { useUi } from "@/stores/ui";
import { choose } from "@/test/choose";
import { toasted } from "@/test/toasts";
import { virtual } from "@/test/virtual";

interface Ok {
  status: "ok";
  data: unknown;
}

/** An event with its seed left to the default. */
type Seedless<T extends { seed: number }> = Omit<T, "seed"> & {
  seed?: number;
};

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
  unreached: [[], []],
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
  knownListener: undefined as
    | ((e: { payload: KnownEvent }) => void)
    | undefined,
  markListener: undefined as ((e: { payload: MarkEvent }) => void) | undefined,
  state: fresh(),
  details: { steps: [], ages: [], room: null } as Details,
  /** Sends a flip of the seed shown, or of the one it names. */
  send(event: Seedless<ChecksEvent>) {
    act(() => backend.listener?.({ payload: { seed: 7, ...event } }));
  },
  stand(event: Seedless<StandingEvent>) {
    act(() => backend.standingListener?.({ payload: { seed: 7, ...event } }));
  },
  hint(event: Seedless<RoomHintsEvent>) {
    act(() => backend.hintsListener?.({ payload: { seed: 7, ...event } }));
  },
  known(hashes: string[]) {
    act(() => backend.knownListener?.({ payload: { seed: 7, hashes } }));
  },
  /** Sends a mark made in another window. */
  mark(event: Seedless<MarkEvent>) {
    act(() => backend.markListener?.({ payload: { seed: 7, ...event } }));
  },
};

const checksDetails = vi.fn((_hash: string) => ok(backend.details));

const checksState = vi.fn((_source: SeedSource) => ok(backend.state));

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
    knownEvent: {
      listen: (cb: (e: { payload: KnownEvent }) => void) => {
        backend.knownListener = cb;
        return Promise.resolve(() => {});
      },
    },
    markEvent: {
      listen: (cb: (e: { payload: MarkEvent }) => void) => {
        backend.markListener = cb;
        return Promise.resolve(() => {});
      },
    },
    stoneReadEvent: { listen: () => Promise.resolve(() => {}) },
  },
  commands: {
    checksState: (source: SeedSource) => checksState(source),
    checksMark: (id: number, hash: string, mark: Mark | null) =>
      checksMark(id, hash, mark),
    checksPick: (id: number, door: string, dungeon: string | null) =>
      checksPick(id, door, dungeon),
    liveLabel: (hash: number, label: string) => liveLabel(hash, label),
    checksDetails: (_source: SeedSource, _id: number, hash: string) =>
      checksDetails(hash),
  },
}));

/** A check one item away: the song. */
const oneAway = { needs: { items: ["Item_FakeSong"] } };
/** A check two items away: the song and the boots. */
const twoAway = { needs: { items: ["Item_FakeSong", "Item_FakeBoots"] } };

afterEach(() => {
  cleanup();
  backend.state = fresh();
  backend.details = { steps: [], ages: [], room: null };
  useChecks.setPath("picked", null);
  useRoute.setState(ROUTE);
  vi.mocked(openUrl).mockClear();
});

const openMenu = async (name: string) =>
  fireEvent.pointerDown(await screen.findByLabelText(`Mark ${name}`), {
    button: 0,
    ctrlKey: false,
  });

async function show() {
  await act(init);
  render(<Checks />, virtual);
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

test("the search is a button by the help until a click or / opens it", async () => {
  await show();
  const button = await screen.findByLabelText("Search checks");
  const group = screen.getByLabelText(/^About /).parentElement;
  expect(group?.contains(button)).toBe(true);
  expect(group?.classList.contains("ml-auto")).toBe(true);
  expect(screen.queryByLabelText("Filter checks")).toBeNull();
  fireEvent.click(button);
  const box = screen.getByLabelText("Filter checks");
  expect(document.activeElement).toBe(box);
  fireEvent.change(box, { target: { value: "front" } });
  fireEvent.blur(box);
  // Holding text, it stays open; Escape clears and closes it.
  fireEvent.keyDown(screen.getByLabelText("Filter checks"), { key: "Escape" });
  expect(useUi.getPath("checks.query")).toBe("");
  expect(screen.queryByLabelText("Filter checks")).toBeNull();
  fireEvent.keyDown(document.body, { key: "/" });
  expect(document.activeElement).toBe(screen.getByLabelText("Filter checks"));
});

test("the known dropdown shows every check, only the known ones, or hides them", async () => {
  await show();
  await screen.findByText("Front left");
  backend.known(["1"]);
  choose("Known filter", "Only known");
  expect(screen.getByText("Front left")).toBeTruthy();
  expect(screen.queryByText("Back left")).toBeNull();
  choose("Known filter", "Hide known");
  expect(screen.queryByText("Front left")).toBeNull();
  expect(screen.getByText("Back left")).toBeTruthy();
  choose("Known filter", "Show known");
  expect(screen.getByText("Front left")).toBeTruthy();
  expect(screen.getByText("Back left")).toBeTruthy();
});

test("an area's heading counts its checks by how they stand", async () => {
  backend.state.rows = [
    row("1", "Kokiri Forest", "Open", { status: "in_logic", known: true }),
    row("2", "Kokiri Forest", "Locked", { status: twoAway }),
    row("3", "Kokiri Forest", "Shut", { status: oneAway }),
    row("4", "Kokiri Forest", "Aside", {
      status: "in_logic",
      mark: { kind: "Skipped" },
    }),
  ];
  await show();
  await screen.findByText("Kokiri Forest");
  for (const said of ["1 available", "2 out of logic", "1 known", "1 skipped"])
    expect(screen.getByText(said)).toBeTruthy();
});

test("a check Link knows shows its item and a mark before collecting it", async () => {
  await show();
  await screen.findByText("Front left");
  // Not known yet: its item is hidden.
  expect(screen.getByText("hidden")).toBeTruthy();
  backend.known(["1"]);
  // Known: the item shows, and a mark says it's revealed, not collected.
  expect(screen.queryByText("hidden")).toBeNull();
  expect(screen.getByText("Item in Front left")).toBeTruthy();
  expect(screen.getByLabelText("Known")).toBeTruthy();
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

test("a flip of another seed, playing while this run doesn't, is dropped", async () => {
  await show();
  await screen.findByText("Kokiri Forest");
  backend.send({ seed: 8, hash: "1", checked: true, by: null, ticked: 9 });
  expect(screen.queryByText("Item in Front left")).toBeNull();
  expect(screen.getByText("1/3")).toBeTruthy();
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
  choose("Filter", "Remaining");
  expect(screen.getByRole("combobox", { name: "Filter" }).textContent).toBe(
    "Remaining",
  );
  expect(screen.queryByText("Back left")).toBeNull();
  expect(screen.getByText("Front left")).toBeTruthy();
  choose("Filter", "Marked");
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

test("a wide list spreads a row's actions across it, Got on the status icon", async () => {
  await show();
  const skip = await screen.findByLabelText("Skip Front left");
  // A container query picks the buttons or the menu by the list's width.
  expect(skip.parentElement?.className).toContain("@4xl:flex");
  expect(
    screen.getByLabelText("Mark Front left").parentElement?.className,
  ).toContain("@4xl:hidden");
  expect(screen.queryByLabelText("Got it Front left")).toBeNull();
  fireEvent.click(skip);
  await waitFor(() =>
    expect(checksMark).toHaveBeenCalledWith(7, "1", { kind: "Skipped" }),
  );
  fireEvent.click(await screen.findByLabelText("Clear the mark on Front left"));
  await waitFor(() => expect(checksMark).toHaveBeenCalledWith(7, "1", null));
});

test("a check marked in another window shows its mark here", async () => {
  await show();
  await screen.findByText("Front left");
  expect(screen.queryByText("Skipped")).toBeNull();
  backend.mark({ hash: "1", mark: { kind: "Skipped" } });
  expect(screen.getByText("Skipped")).toBeTruthy();
  // Another seed's mark is not this list's.
  backend.mark({ seed: 8, hash: "1", mark: null });
  expect(screen.getByText("Skipped")).toBeTruthy();
  backend.mark({ hash: "1", mark: null });
  expect(screen.queryByText("Skipped")).toBeNull();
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
  await screen.findByRole("combobox", { name: "Filter" });
  choose("Filter", "Remaining");
  fireEvent.click(screen.getByLabelText("Search checks"));
  fireEvent.change(screen.getByPlaceholderText("Filter checks"), {
    target: { value: "front" },
  });
  cleanup();
  render(<Checks />, virtual);
  expect(screen.getByRole("combobox", { name: "Filter" }).textContent).toBe(
    "Remaining",
  );
  expect(
    (screen.getByPlaceholderText("Filter checks") as HTMLInputElement).value,
  ).toBe("front");
  expect(useUi.getState().checks).toEqual({
    query: "front",
    filter: "remaining",
    known: "all",
    sort: "area",
    folds: {},
  });
});

test("another run loads its checks, keeping the old ones until they come", async () => {
  await show();
  await screen.findByText("Front left");
  checksState.mockClear();
  let send = (_: Ok) => {};
  checksState.mockReturnValueOnce(
    new Promise((resolve) => {
      send = resolve;
    }),
  );
  act(() => useRoute.setPath("run", "other-run"));
  expect(checksState).toHaveBeenCalledExactlyOnceWith({ Run: "other-run" });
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

test("a mark that fails toasts why", async () => {
  await show();
  checksMark.mockResolvedValueOnce({ status: "error", error: "Disk full" });
  await openMenu("Front left");
  fireEvent.click(await screen.findByText("Skip"));
  expect((await toasted("Disk full")).kind).toBe("error");
});

test("a note being typed stays open when its check ticks out of the filter", async () => {
  await show();
  await screen.findByText("Kokiri Forest");
  choose("Filter", "Remaining");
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
  hinted: null,
  pick: null,
  ...patch,
});

test("an agent's run draws nothing that writes, and follows no game", async () => {
  backend.state.doors = [door("deku-tree", "Deku Tree")];
  useRoute.setState({ tab: "Checks", boot: "fake-boot" });
  await show();
  await screen.findByText("Front left");
  expect(checksState).toHaveBeenLastCalledWith({ Boot: "fake-boot" });
  expect(screen.queryByLabelText("Mark Front left")).toBeNull();
  expect(screen.queryByRole("button", { name: "Got Front left" })).toBeNull();
  expect(screen.queryByLabelText(/^Pick /)).toBeNull();
  // The seed it played may be the one playing now.
  backend.known(["1"]);
  expect(screen.queryByLabelText("Known")).toBeNull();
  // Reading it stays whole.
  expect(screen.getByLabelText("Search checks")).toBeTruthy();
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
        seed: 7,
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

test("a stone's word on a door shows over a pick, in the hint colour, until found", async () => {
  const hinted = { pick: "deku-tree", hinted: "fake-cave" };
  backend.state = {
    ...backend.state,
    doors: [
      door("deku-tree", "Deku Tree", hinted),
      door("fake-cave", "Fake Cave", { found: "deku-tree", ...hinted }),
    ],
  };
  await show();
  const said = await screen.findByText("Fake Cave");
  expect(said.className).toContain("text-ap-ink");
  expect(screen.getByText("Deku Tree").className).not.toContain("text-ap-ink");
  // Still unfound, and still hers to guess.
  expect(screen.getByText("1/2")).toBeTruthy();
  expect(screen.getByLabelText("Pick FakeArea, Deku Tree door")).toBeTruthy();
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
test("with no seed, it points to Play", async () => {
  useChecks.setState({ loaded: true, id: null });
  useRoute.setPath("tab", "Checks");
  render(<Checks />, virtual);
  expect(
    screen.getByText("Generate this run's seed on Play first."),
  ).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Go to Play" }));
  expect(useRoute.getState().tab).toBe("Play");
});

test("each check reads Available or Needs N, never Unavailable", async () => {
  backend.state.rows = [
    row("1", "Kokiri Forest", "Open", { status: "in_logic" }),
    row("2", "Kokiri Forest", "Locked", { status: twoAway }),
    row("3", "Kokiri Forest", "Shut", { status: oneAway }),
    row("4", "Kokiri Forest", "Got", { status: "done", checked: true }),
    row("5", "Kokiri Forest", "Unasked"),
  ];
  await show();
  await screen.findByText("Kokiri Forest");
  for (const name of ["Available", "Needs 2", "Needs 1", "Done"])
    expect(screen.getByLabelText(name)).toBeTruthy();
  for (const gone of ["Unavailable", "Never available"])
    expect(screen.queryByLabelText(gone)).toBeNull();
  expect(screen.getByText("1 available")).toBeTruthy();
});

test("a skipped check's icon says so in its own colour", async () => {
  backend.state.rows = [
    row("1", "Kokiri Forest", "Open", { status: "in_logic" }),
    row("2", "Kokiri Forest", "Aside", {
      status: "in_logic",
      mark: { kind: "Skipped" },
    }),
  ];
  await show();
  await screen.findByText("Kokiri Forest");
  const open = screen.getByLabelText("Available").getAttribute("class");
  const skipped = screen.getByLabelText("Skipped, Available");
  expect(skipped.getAttribute("class")).toContain("text-gold-ink");
  expect(open).not.toContain("text-gold-ink");
});

test("a Needs check's detail counts the items it needs", async () => {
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
  expect(detail.textContent).toContain("Needs 2");
  expect(detail.textContent).not.toContain("To find");
  expect(detail.textContent).not.toMatch(/Unavailable|Never available/);
});

test("logic's changes move a check in and out of the Available filter", async () => {
  backend.state.rows = [
    row("1", "Kokiri Forest", "Open", { status: "in_logic" }),
    row("2", "Kokiri Forest", "Locked", { status: oneAway }),
  ];
  await show();
  await screen.findByText("Kokiri Forest");
  choose("Filter", "Available");
  expect(screen.getByText("Open")).toBeTruthy();
  expect(screen.queryByText("Locked")).toBeNull();
  backend.stand({
    statuses: [{ hash: "2", status: "in_logic" }],
    unreached: [[], []],
  });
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

/** The slingshot room's door: the scrub before it beaten, with the song. */
const scrub = {
  from: "Scrub Before Slingshot",
  to: "Slingshot Room",
  words: "beat-deku-scrub",
  met: false,
  items: ["Item_FakeSong"],
  reach: false,
  flag: null,
};

/** The door into the check's area, which Link doesn't reach yet. */
const enter = {
  from: null,
  to: "Fake Cavern",
  words: "Enter Fake Cavern",
  met: false,
  items: [],
  reach: true,
  flag: null,
};

/** A check behind the scrub, with nothing of its own. */
const behindScrub: Details = {
  steps: [scrub],
  ages: [{ age: "Child", items: ["Fairy Slingshot or Song of Storms"] }],
  room: "Slingshot Room",
};

/** The check field of the issue form Report a bug last opened. Its
 * "what happened" stays empty for the player to write. */
async function issueNote() {
  await waitFor(() => expect(openUrl).toHaveBeenCalled());
  const url = new URL(vi.mocked(openUrl).mock.calls.at(-1)?.[0] ?? "");
  expect(url.searchParams.get("template")).toBe("check.yml");
  expect(url.searchParams.get("what")).toBe("");
  return url.searchParams.get("check") ?? "";
}

test("Report a bug opens the issue form with the check's details", async () => {
  backend.state.rows = [
    row("1", "Kokiri Forest", "Front left", { status: oneAway }),
  ];
  backend.details = behindScrub;
  await show();
  fireEvent.click(await screen.findByRole("button", { name: "Front left" }));
  fireEvent.click(await screen.findByRole("button", { name: "Report a bug" }));
  const note = await issueNote();
  expect(note).toContain("Check: Front left");
  expect(note).toContain("Area: Kokiri Forest");
  expect(note).toContain("Hash: 1");
  expect(note).toContain("Needs: beat-deku-scrub");
  expect(note).toContain(
    "Way: Scrub Before Slingshot → Slingshot Room: beat-deku-scrub (lacking)",
  );
  expect(note).not.toMatch(/\/Users|\\|Item_B/);
});

test("a report's Way starts with the area's door, then the way inside it", async () => {
  backend.state.rows = [
    row("1", "Kokiri Forest", "Front left", { status: oneAway }),
  ];
  backend.details = {
    steps: [enter, scrub],
    ages: [{ age: "Child", items: [null, "Fairy Slingshot"] }],
    room: "Slingshot Room",
  };
  await show();
  fireEvent.click(await screen.findByRole("button", { name: "Front left" }));
  fireEvent.click(await screen.findByRole("button", { name: "Report a bug" }));
  const note = await issueNote();
  expect(note).toContain("Needs: Enter Fake Cavern and beat-deku-scrub");
  expect(note).toContain(
    "Way: Enter Fake Cavern (lacking); Scrub Before Slingshot → Slingshot Room: beat-deku-scrub (lacking)",
  );
});

test("hovering Needs shows the area's door by the area, never as a warp", async () => {
  backend.state.rows = [
    row("1", "Kokiri Forest", "Grotto", { status: oneAway }),
  ];
  backend.details = {
    steps: [enter, scrub],
    ages: [{ age: "Child", items: [null, "Fairy Slingshot"] }],
    room: "Slingshot Room",
  };
  await show();
  fireEvent.click(await screen.findByRole("button", { name: "Grotto" }));
  const detail = await screen.findByLabelText("Check detail");
  const needs = await within(detail).findByText("Enter Slingshot Room");
  needs.closest<HTMLElement>("[tabindex]")?.focus();
  const way = (await screen.findByRole("tooltip")).textContent;
  expect(way).toContain("Fake Cavern✗ Enter Fake Cavern");
  expect(way).not.toContain("Warp");
});

test("the detail says what a check takes, and a click shows what it holds and where", async () => {
  const locked = row("1", "Kokiri Forest", "Grotto", {
    status: oneAway,
  });
  const giver = row("2", "Kokiri Forest", "Stump", { status: "in_logic" });
  backend.state.rows = [
    { ...locked, spot: { ...locked.spot, item_name: "Hover Boots" } },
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
  backend.details = behindScrub;
  await show();
  fireEvent.click(await screen.findByRole("button", { name: "Grotto" }));
  const detail = await screen.findByLabelText("Check detail");
  await waitFor(() =>
    expect(detail.textContent).toContain("Needs: Enter Slingshot Room"),
  );
  expect(detail.textContent).toContain("Age: child");
  expect(detail.textContent).toContain("Needs 1");
  const holds = within(detail).getByRole("button", {
    name: "Show what it holds",
  });
  fireEvent.click(holds);
  expect(detail.textContent).toContain("Holds: Hover Boots");
  expect(
    within(detail).queryByRole("button", { name: "Show what it holds" }),
  ).toBeNull();
  fireEvent.click(
    within(detail).getByRole("button", { name: "Show where the items are" }),
  );
  expect(detail.textContent).toContain(
    "Where: Song of Storms (round 3, Kokiri Forest · Stump)",
  );
});

test("hovering Needs shows the way there, and an age its items", async () => {
  backend.state.rows = [
    row("1", "Kokiri Forest", "Grotto", { status: oneAway }),
  ];
  backend.details = {
    steps: [{ ...scrub, from: "Deku Tree", to: "Deku Tree", met: true }, scrub],
    ages: [{ age: "Child", items: ["Kokiri Sword", "Fairy Slingshot"] }],
    room: "Slingshot Room",
  };
  await show();
  fireEvent.click(await screen.findByRole("button", { name: "Grotto" }));
  const detail = await screen.findByLabelText("Check detail");
  const needs = await within(detail).findByText("Enter Slingshot Room");
  needs.closest<HTMLElement>("[tabindex]")?.focus();
  const way = (await screen.findByRole("tooltip")).textContent;
  expect(way).toContain("Deku Tree✓ beat-deku-scrub");
  expect(way).toContain(
    "Scrub Before Slingshot → Slingshot Room✗ beat-deku-scrub",
  );
  within(detail).getByText("child").focus();
  await waitFor(() =>
    expect(screen.getByRole("tooltip").textContent).toBe(
      "beat-deku-scrubKokiri Sword",
    ),
  );
});

test("Needs names the check's room to enter and the check's own rule, the way left to the hover", async () => {
  backend.state.rows = [
    row("1", "Kokiri Forest", "Grotto", { status: oneAway }),
  ];
  const own = { ...scrub, from: null, to: null, words: "break-grass" };
  backend.details = {
    steps: [enter, { ...scrub, met: true }, own],
    ages: [{ age: "Child", items: [null, "Kokiri Sword", "Kokiri Sword"] }],
    // A room past the way's last step that asks anything.
    room: "Scrub Puzzle",
  };
  await show();
  fireEvent.click(await screen.findByRole("button", { name: "Grotto" }));
  const detail = await screen.findByLabelText("Check detail");
  await waitFor(() =>
    expect(detail.textContent).toContain(
      "Needs: Enter Scrub Puzzle and break-grass",
    ),
  );
  expect(detail.textContent).not.toContain("beat-deku-scrub");
  // Unmet while any step of the way is: here the area's door.
  const enters = within(detail).getByText("Enter Scrub Puzzle");
  expect(enters.className).toContain("font-medium");
});

test("a check that takes nothing says so", async () => {
  backend.state.rows = [
    row("1", "Kokiri Forest", "Grotto", { status: "in_logic" }),
  ];
  backend.details = {
    steps: [],
    ages: [{ age: "Adult", items: [] }],
    room: "Grotto",
  };
  await show();
  fireEvent.click(await screen.findByRole("button", { name: "Grotto" }));
  const detail = await screen.findByLabelText("Check detail");
  await waitFor(() => expect(detail.textContent).toContain("Needs: nothing"));
  expect(detail.textContent).toContain("Age: adult");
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
