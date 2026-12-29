import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { DevLogic, DevRoom } from "@/bindings";
import { OFF } from "@/features/map-view/dev-view";
import { keep, state } from "@/features/map-view/fixture";
import { OutlinedZones } from "@/features/map-view/outlined-zones";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { roomKey } from "@/features/map-view/rooms-data";
import type { Corner } from "@/lib/map/rings";
import { toast, toasts } from "@/lib/toast";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";
import { onBothMaps } from "@/test/both-maps";
import { found } from "@/test/map-points";
import { OnMap } from "@/test/on-map";

const calls = vi.hoisted(() => ({ rooms: vi.fn(), save: vi.fn() }));

vi.mock("@/bindings", () => ({
  commands: { devMapRooms: calls.rooms, devOutlineZones: calls.save },
}));

const ok = (data: unknown) => ({ status: "ok", data });
const none = { checks: 0, switches: 0, exits: 0 };

/** A square 40 across from (`x`, 0). */
const square = (x: number): Corner[] => [
  [x, 0],
  [x + 40, 0],
  [x + 40, 40],
  [x, 40],
];

const zone = (part: string, x: number, drawn: boolean) =>
  ({
    room: 3,
    part,
    part_name: `Fake ${part}`,
    leaf: "fake-room",
    outline: [square(x)],
    heights: [[1, 1, 1, 1]],
    floor: "1F",
    label: [x + 20, 20],
    checks: [],
    exits: [],
    drawn,
  }) as unknown as DevRoom;

const settle = () => act(() => new Promise<void>((done) => setTimeout(done)));

const level = { area: "FakeKeep", age: 0 as const, floor: "1F" };

let version = 300;

/** Zones `b` at 0 and `c` at 100 on the map, while all are edited or not. */
async function show({ edits = true, drawn = true } = {}) {
  version += 1;
  calls.rooms.mockResolvedValue(
    ok({ rooms: [zone("b", 0, drawn), zone("c", 100, drawn)], links: [] }),
  );
  useShell.setPath("pages", { editZones: edits });
  const logic = { version } as DevLogic;
  const dev = { ...OFF, on: true, logic };
  const panel = createPanel({ state: state(), level, dev });
  render(
    <PanelContext value={panel}>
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
  await settle();
}

/** Drags `el` from (20, 20) to `to`, and lets go. */
async function pull(el: Element, [clientX, clientY]: Corner, more = {}) {
  const at = { pointerId: 1, clientX, clientY, ...more };
  fireEvent.pointerDown(el, { ...at, clientX: 20, clientY: 20 });
  await settle();
  fireEvent.pointerMove(el, at);
  fireEvent.pointerUp(el, at);
  fireEvent.click(el);
  await settle();
}

const floor = () => found('[data-zone="3:b"]');
const name = () => found('[aria-label="Zone Fake b"]');
const picked = () => useChecks.getState().picked;
const saved = () => calls.save.mock.lastCall?.[0]?.[0]?.outline;
const rings = () => saved()?.rings;

beforeEach(() => {
  calls.save.mockImplementation(async () =>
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
  test.each([
    ["floor", floor],
    ["name", name],
  ])(
    "while every zone is edited, a drag on a zone's %s moves it whole, and a click opens it",
    async (_, el) => {
      await show();
      await pull(el(), [25, 90]);
      expect(calls.save).toHaveBeenCalledTimes(1);
      expect(rings()).toEqual([square(5).map(([x, z]) => [x, z + 70])]);
      expect(saved()?.heights).toEqual([[1, 1, 1, 1]]);
      expect(toasts()[0]?.text).toBe("Zone moved");
      expect(picked()).toBeNull();
      await pull(el(), [21, 20]);
      expect(calls.save).toHaveBeenCalledTimes(1);
      expect(picked()).toBe(roomKey({ map: "FakeKeep", room: 3, part: "b" }));
    },
  );

  test("it snaps to another zone by its nearest corner", async () => {
    await show();
    await pull(floor(), [75, 23]);
    expect(rings()).toEqual([square(60)]);
  });

  test("Alt held as it moves leaves it where it's put", async () => {
    await show();
    await pull(floor(), [75, 23], { altKey: true });
    expect(rings()).toEqual([square(55).map(([x, z]) => [x, z + 3])]);
  });

  test.each([
    ["with Edit zones off", { edits: false }, {}],
    ["in a place not hand-owned", { drawn: false }, {}],
    ["with shift held, which picks checks", {}, { shiftKey: true }],
  ])("a drag %s leaves the zone alone", async (_, shown, more) => {
    await show(shown);
    await pull(floor(), [60, 90], more);
    expect(calls.save).not.toHaveBeenCalled();
  });
});
