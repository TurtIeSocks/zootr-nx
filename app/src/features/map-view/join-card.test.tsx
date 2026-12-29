import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { DevJoins, DevLogic, DevRoom } from "@/bindings";
import { OFF } from "@/features/map-view/dev-view";
import { keep, state } from "@/features/map-view/fixture";
import { JoinCard } from "@/features/map-view/join-card";
import { dropsSaid } from "@/features/map-view/join-picks";
import { openPen } from "@/features/map-view/outline-draft";
import { OutlinedZones } from "@/features/map-view/outlined-zones";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { roomKey } from "@/features/map-view/rooms-data";
import { toast, toasts } from "@/lib/toast";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";
import { onBothMaps } from "@/test/both-maps";
import { found } from "@/test/map-points";
import { OnMap } from "@/test/on-map";

const calls = vi.hoisted(() => ({
  rooms: vi.fn(),
  would: vi.fn(),
  join: vi.fn(),
}));

vi.mock("@/bindings", () => ({
  commands: {
    devMapRooms: calls.rooms,
    devJoins: calls.would,
    devJoin: calls.join,
  },
}));

const ok = (data: unknown) => ({ status: "ok", data });
const none = { checks: 0, switches: 0, exits: 0 };

const zone = (part: string, x: number) =>
  ({
    room: 3,
    part,
    part_name: `Fake ${part}`,
    leaf: "fake-room",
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
    exits: [],
    drawn: true,
  }) as unknown as DevRoom;

const does: DevJoins = { refused: null, kept: null, links: 0, asks: [] };
const level = { area: "FakeKeep", age: 0 as const, floor: "1F" };

let version = 900;

/** Zones `b`, `c` and `d` on the map, with the card beside it. */
async function show(edits = false) {
  version += 1;
  useShell.setPath("pages", { editZones: edits });
  const dev = { ...OFF, on: true, logic: { version } as DevLogic };
  const panel = createPanel({ state: state(), level, dev });
  render(
    <PanelContext value={panel}>
      <JoinCard />
      <OnMap>
        <OutlinedZones
          area={keep()}
          level={level}
          frame={[0, 0, 200, 200]}
          r={1}
        />
      </OnMap>
    </PanelContext>,
  );
  await act(async () => {});
}

/** Shift-clicks the floor of each of `parts` in turn. */
async function pick(...parts: string[]) {
  for (const part of parts) {
    const el = found(`[data-zone="3:${part}"]`);
    fireEvent.pointerDown(el, { shiftKey: true });
    fireEvent.click(el, { shiftKey: true });
  }
  await act(async () => {});
}

const key = (part: string) => roomKey({ map: "FakeKeep", room: 3, part });
const lit = () =>
  [...document.querySelectorAll("[data-joins]")].map((el) =>
    el.getAttribute("data-zone"),
  );
const card = () => screen.queryByRole("region", { name: "Join zones" });
const button = (name: string) => screen.queryByRole("button", { name });
const kept = () => screen.getByRole("combobox", { name: "Zone kept" });

beforeEach(() => {
  calls.rooms.mockResolvedValue(
    ok({ rooms: [zone("b", 0), zone("c", 50), zone("d", 100)], links: [] }),
  );
  calls.would.mockResolvedValue(ok(does));
  calls.join.mockImplementation(async () =>
    ok({
      joined: none,
      left: none,
      unplaced: [],
      floorless: [],
      edit: 1,
      version,
    }),
  );
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  vi.unstubAllGlobals();
  for (const t of toasts()) toast.dismiss(t.id);
  useChecks.setState({ picked: null });
  useShell.setPath("pages", undefined);
});

onBothMaps(() => {
  test.each([false, true])(
    "shift clicks pick zones, and Join saves them as the first (all edited: %s)",
    async (edits) => {
      await show(edits);
      await pick("c");
      expect(lit()).toEqual(["3:c"]);
      expect(card()).toBeNull();
      await pick("b", "d", "d");
      expect(lit()).toEqual(["3:b", "3:c"]);
      expect(card()?.textContent).toContain("2 zones picked");
      expect(useChecks.getState().picked).toBeNull();
      fireEvent.click(button("Join") as Element);
      await waitFor(() => expect(lit()).toEqual([]));
      const zones = [
        ["fake-room", "c"],
        ["fake-room", "b"],
      ];
      const picked = { map: "FakeKeep", zones };
      expect(calls.join.mock.calls).toEqual([[picked, "c", 3]]);
      await waitFor(() => expect(useChecks.getState().picked).toBe(key("c")));
      expect(toasts()[0]?.text).toBe("2 zones joined into Fake c");
    },
  );
});

test("a plain click still opens the zone, and so does any with a tool out", async () => {
  await show();
  fireEvent.click(found('[data-zone="3:b"]'));
  expect(useChecks.getState().picked).toBe(key("b"));
  await pick("b", "c");
  act(openPen);
  expect(lit()).toEqual([]);
  await pick("d");
  expect(lit()).toEqual([]);
  expect(useChecks.getState().picked).toBe(key("d"));
});

test("the list's pick is the one kept", async () => {
  await show();
  await pick("b", "c");
  expect(kept().textContent).toBe("Fake b");
  act(() => useShell.setPath("pages.joins.keep", key("c")));
  expect(kept().textContent).toBe("Fake c");
  fireEvent.click(button("Join") as Element);
  await waitFor(() => expect(calls.join.mock.calls[0]?.[1]).toBe("c"));
  // Dropped, it's the first's turn again.
  await waitFor(() => expect(lit()).toEqual([]));
});

test("the one logic names is kept, whatever was picked first", async () => {
  calls.would.mockResolvedValue(ok({ ...does, kept: "c" }));
  await show();
  await pick("b", "c");
  expect(kept().textContent).toBe("Fake c");
  expect(kept().hasAttribute("disabled")).toBe(true);
  fireEvent.click(button("Join") as Element);
  await waitFor(() => expect(calls.join.mock.calls[0]?.[1]).toBe("c"));
});

test("zones that can't be one say why, with no Join", async () => {
  const refused = "Fake b lies over Fake c";
  calls.would.mockResolvedValue(ok({ ...does, refused }));
  await show();
  await pick("b", "c");
  expect(card()?.textContent).toContain(refused);
  expect(button("Join")).toBeNull();
  fireEvent.click(button("Clear") as Element);
  expect(lit()).toEqual([]);
});

test("a join that fails keeps them picked, and Escape drops them", async () => {
  calls.join.mockResolvedValue({ status: "error", error: "Fake reason" });
  await show();
  await pick("b", "c");
  fireEvent.click(button("Join") as Element);
  await waitFor(() => expect(toasts()[0]?.text).toContain("Fake reason"));
  expect(lit()).toHaveLength(2);
  fireEvent.keyDown(window, { key: "Escape" });
  expect(lit()).toEqual([]);
});

test.each([
  [0, [], null],
  [1, [], "1 link between them"],
  [2, ["bow"], "2 links between them, 1 asks for bow"],
  [1, ["bow"], "1 link between them, which asks for bow"],
  [2, ["bow", "bow"], "2 links between them, which ask for bow"],
  [4, ["bow", "bow", "bombs"], "4 links between them, 3 ask for bow, bombs"],
])("%i links that ask for %j go as %j", (links, asks, said) => {
  expect(dropsSaid({ ...does, links, asks })).toBe(said);
});
