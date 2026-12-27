import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { DevLogic, DevRoom, LinkLine } from "@/bindings";
import { OFF } from "@/features/map-view/dev-view";
import { keep, state } from "@/features/map-view/fixture";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { openPart, roomKey } from "@/features/map-view/rooms-data";
import { ZoneCorners } from "@/features/map-view/zone-corners";
import { toast, toasts } from "@/lib/toast";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";
import { onBothMaps, viewNow } from "@/test/both-maps";
import { OnMap } from "@/test/on-map";

const calls = vi.hoisted(() => ({ rooms: vi.fn(), add: vi.fn() }));

vi.mock("@/bindings", () => ({
  commands: { devMapRooms: calls.rooms, devAddLink: calls.add },
}));

const ok = (data: unknown) => ({ status: "ok", data });

const box = (x: number): [number, number][][] => [
  [
    [x, 0],
    [x + 40, 0],
    [x + 40, 40],
    [x, 40],
  ],
];

const zone = (part: string, x: number, more: Partial<DevRoom> = {}) =>
  ({
    room: 3,
    part,
    part_name: `Fake ${part}`,
    place: "fake-keep",
    leaf: "fake-room",
    outline: box(x),
    floor: "1F",
    label: [x + 20, 20],
    drawn: true,
    ...more,
  }) as DevRoom;

const level = { area: "FakeKeep", age: 0 as const, floor: "1F" };

let version = 400;

const settle = () => act(() => new Promise<void>((done) => setTimeout(done)));

/** The map with `rooms` on it, zone `b`'s card open. */
async function show(rooms: DevRoom[], links: Partial<LinkLine>[] = []) {
  version += 2;
  calls.rooms.mockResolvedValue(ok({ rooms, links }));
  const logic = { version } as DevLogic;
  const dev = { ...OFF, on: true, logic };
  const panel = createPanel({ state: state(), level, dev });
  openPart({ map: "FakeKeep", room: 3, part: "b" });
  render(
    <PanelContext value={panel}>
      <OnMap>
        <ZoneCorners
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

const marks = () =>
  [...document.querySelectorAll('[aria-label^="Link "]')].map((e) =>
    e.getAttribute("aria-label"),
  );

/** `b`, `c` and `d` in a row, each beside the next. */
const ROW = [zone("b", 0), zone("c", 40), zone("d", 80)];

beforeEach(() => {
  calls.add.mockImplementation(async () =>
    ok({ edit: 1, what: "link change", version }),
  );
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  for (const t of toasts()) toast.dismiss(t.id);
  useChecks.setState({ picked: null });
  useShell.setPath("pages", undefined);
});

onBothMaps(() => {
  test("a mark shows where the zone open meets another, and every pair's while all are edited", async () => {
    await show(ROW);
    expect(marks()).toEqual(["Link Fake b and Fake c"]);
    act(() => useShell.setPath("pages.editZones", true));
    expect(marks()).toEqual([
      "Link Fake b and Fake c",
      "Link Fake c and Fake d",
    ]);
  });

  test("one shows as soon as a zone snaps to another, before its save", async () => {
    await show([zone("b", 0), zone("c", 60)]);
    expect(marks()).toEqual([]);
    const key = roomKey({ map: "FakeKeep", room: 3, part: "c" });
    act(() => useShell.setPath("pages.zoneEdits", { [key]: box(40) }));
    expect(marks()).toHaveLength(1);
  });

  test.each([
    ["of two places", { place: "fake-field" }],
    ["on two floors", { floor: "2F" }],
  ])("two zones %s have no mark", async (_, more) => {
    await show([zone("b", 0), zone("c", 40, more)]);
    expect(marks()).toEqual([]);
  });

  test.each([
    ["to", { from_room: 3, from: "b", to: 3, to_part: "c" }],
    ["back from", { from_room: 3, from: "c", to: 3, to_part: "b" }],
  ])(
    "a click where a link goes %s the other starts another",
    async (_, link) => {
      await show([zone("b", 0), zone("c", 40)], [link]);
      const mark = document.querySelector(
        '[aria-label="Add another link between Fake b and Fake c"]',
      );
      if (!mark) throw new Error("no mark");
      fireEvent.click(mark);
      expect(calls.add).not.toHaveBeenCalled();
      const pages = useShell.getState().pages;
      expect(pages?.cardFolds?.links).toBe(true);
      expect(pages?.linking).toEqual({
        from: roomKey({ map: "FakeKeep", room: 3, part: "b" }),
        to: "3:c",
      });
    },
  );

  test("a click links the two once, a free walk both ways, and opens the card there", async () => {
    await show(ROW);
    const mark = document.querySelector('[aria-label^="Link "]') as Element;
    fireEvent.click(mark);
    fireEvent.click(mark);
    await settle();
    expect(calls.add).toHaveBeenCalledExactlyOnceWith(
      { leaf: "fake-room", from: "b", to: 3, to_part: "c", via: "walk" },
      { chips: [], rest: "always" },
      "",
      true,
    );
    expect(toasts()[0]?.text).toBe("Fake b and Fake c linked");
    const pages = useShell.getState().pages;
    expect(pages?.cardFolds?.links).toBe(true);
    expect(pages?.linked).toBe("3:c:walk");
  });

  test.each([
    ["up", 1, 4.4, ", 3.4 m up"],
    ["down", 9, 1, ", 8.0 m down"],
    ["on one level", 1, 1.3, ""],
  ])("in 3D a mark says how far %s it is", async (_, from, to, said) => {
    const high = (y: number) => ({ heights: [[y, y, y, y]] });
    await show([zone("b", 0, high(from)), zone("c", 40, high(to))]);
    const rise = viewNow() ? said : "";
    expect(marks()).toEqual([`Link Fake b and Fake c${rise}`]);
  });
});
