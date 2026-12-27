import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { DevLogic, DevRoom } from "@/bindings";
import { OFF } from "@/features/map-view/dev-view";
import { state } from "@/features/map-view/fixture";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { openPart, roomKey } from "@/features/map-view/rooms-data";
import { toast, toasts } from "@/lib/toast";
import { useChecks } from "@/stores/checks";
import { DraftMap } from "@/test/draft-map";
import { press } from "@/test/map-points";

const calls = vi.hoisted(() => ({
  rooms: vi.fn(),
  remove: vi.fn(),
  undo: vi.fn(),
}));

vi.mock("@/bindings", () => ({
  commands: {
    devMapRooms: calls.rooms,
    devDeleteZone: calls.remove,
    devUndo: calls.undo,
  },
}));

const ok = (data: unknown) => ({ status: "ok", data });

const HALL = { map: "FakeKeep", room: 3, part: "a" };
const LEDGE = { ...HALL, part: "b" };

const part = (more: Partial<DevRoom>) =>
  ({
    room: 3,
    leaf: "fake-room",
    outline: [],
    drawn: true,
    ...more,
  }) as DevRoom;

const RING: [number, number][][] = [
  [
    [0, 0],
    [4, 0],
    [4, 4],
  ],
];

const settle = () => act(() => new Promise<void>((done) => setTimeout(done)));
const picked = () => useChecks.getState().picked;

/** Presses Delete on `el`, once what it does is done. */
async function remove(key = "Backspace", el: Element | Window = window) {
  fireEvent.keyDown(el, { key });
  await settle();
}

let version = 200;

beforeEach(async () => {
  version += 2;
  calls.rooms.mockResolvedValue(
    ok({
      rooms: [
        part({ part: "a" }),
        part({ part: "b", part_name: "Fake Ledge", outline: RING }),
        part({ part: "c" }),
      ],
      links: [],
    }),
  );
  const turn = ok({ edit: 7, what: "zone's deletion", version });
  calls.remove.mockResolvedValue(turn);
  calls.undo.mockResolvedValue(turn);
  const panel = createPanel({
    state: state(),
    level: { area: "FakeKeep", age: 0, floor: "1F" },
    dev: { ...OFF, on: true, logic: { version } as DevLogic },
  });
  render(
    <PanelContext value={panel}>
      <DraftMap />
      <input />
      <div role="dialog">
        <button type="button">Fake</button>
      </div>
    </PanelContext>,
  );
  openPart(LEDGE);
  await settle();
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  for (const t of toasts()) toast.dismiss(t.id);
  useChecks.setState({ picked: null });
});

test("Delete takes the zone open, and an undo brings it and its card back", async () => {
  await remove();
  expect(calls.remove).toHaveBeenCalledExactlyOnceWith("fake-room", "b");
  expect(picked()).toBe(roomKey(HALL));
  expect(toasts()[0]?.text).toBe("Fake Ledge deleted");
  press();
  await settle();
  expect(picked()).toBe(roomKey(LEDGE));
  press({ shiftKey: true });
  await settle();
  expect(picked()).toBe(roomKey(HALL));
});

test("one that can't be deleted stays open, and says why", async () => {
  calls.remove.mockResolvedValue({ status: "error", error: "a link names it" });
  await remove("Delete");
  expect(picked()).toBe(roomKey(LEDGE));
  expect(toasts()[0]?.text).toContain("a link names it");
});

test.each([
  ["the room itself", HALL],
  ["a part with no outline", { ...HALL, part: "c" }],
  ["a zone of another map", { ...LEDGE, map: "FakeOther" }],
])("Delete leaves %s alone", async (_, at) => {
  openPart(at);
  await remove();
  expect(calls.remove).not.toHaveBeenCalled();
});

test("Delete in a text box or a dialog is theirs", async () => {
  await remove("Backspace", document.querySelector("input") as Element);
  await remove("Backspace", document.querySelector("button") as Element);
  expect(calls.remove).not.toHaveBeenCalled();
});
