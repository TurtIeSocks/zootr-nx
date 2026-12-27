import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { DevLogic, DevRoom } from "@/bindings";
import { OFF } from "@/features/map-view/dev-view";
import { field, state } from "@/features/map-view/fixture";
import { MapPickLayer } from "@/features/map-view/map-pick-layer";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { useShell } from "@/stores/shell";
import { GROUND, onBothMaps, viewNow } from "@/test/both-maps";
import { found } from "@/test/map-points";
import { OnMap } from "@/test/on-map";

const calls = vi.hoisted(() => ({ rooms: vi.fn() }));

vi.mock("@/bindings", () => ({
  commands: {
    devMapRooms: calls.rooms,
    mapGameRooms: async () => ({ status: "ok", data: {} }),
  },
}));

const MAP = "FakeField_Child";

/** A zone of the field from 0,0 to `size`, its own spot at `height`. */
const zone = (part: string, size: number, height: number | null) =>
  ({
    room: 0,
    part,
    leaf: "overworld/fake-field",
    outline: [
      [
        [0, 0],
        [size, 0],
        [size, size],
        [0, size],
      ],
    ],
    heights: [],
    height,
    floor: "1F",
    drawn: true,
  }) as unknown as DevRoom;

/** The field, a bridge over it, and the bed under that. */
const ROOMS = [
  { ...zone("a", 0, null), outline: [] },
  zone("b", 40, GROUND + 7),
  zone("c", 20, GROUND),
];

const level = { area: "FakeField", age: 0 as const, floor: null };
const take = vi.fn();

beforeEach(() => {
  calls.rooms.mockResolvedValue({
    status: "ok",
    data: { rooms: ROOMS, links: [] },
  });
  useShell.setPath("pages.mapPick", { want: "part", map: MAP, by: "a", take });
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  vi.unstubAllGlobals();
  useShell.setPath("pages", undefined);
});

onBothMaps(() => {
  /** Clicks the map at `x`, `z`, asked for a room or zone. */
  const click = async (x: number, z: number) => {
    const logic = { version: 1 } as DevLogic;
    render(
      <PanelContext
        value={createPanel({
          state: state(),
          level,
          dev: { ...OFF, on: true, logic },
        })}
      >
        <OnMap>
          <MapPickLayer
            area={field()}
            level={level}
            frame={[0, 0, 100, 72]}
            r={1}
          />
        </OnMap>
      </PanelContext>,
    );
    await act(() => new Promise<void>((done) => setTimeout(done)));
    await act(async () => {
      fireEvent.click(found("[data-part-surface]"), { clientX: x, clientY: z });
    });
  };

  test("a click picks the zone on the floor clicked, and stops asking", async () => {
    await click(10, 10);
    // From above, the first drawn there.
    const part = viewNow() ? "c" : "b";
    expect(take).toHaveBeenCalledExactlyOnceWith({ room: 0, part });
    expect(useShell.getState().pages?.mapPick).toBeUndefined();
  });

  test("a click under a zone picks the room it's in", async () => {
    await click(30, 30);
    const part = viewNow() ? "a" : "b";
    expect(take).toHaveBeenCalledExactlyOnceWith({ room: 0, part });
  });
});
