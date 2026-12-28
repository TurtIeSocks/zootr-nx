import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { PaintCard } from "@/features/map-view/paint-card";
import { openPaint, paintNow, setPaint } from "@/features/map-view/paint-tool";
import { toasts } from "@/lib/toast";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";
import { showPaint } from "@/test/paint-map";

const calls = vi.hoisted(() => ({
  rooms: vi.fn(),
  gaps: vi.fn(),
  save: vi.fn(),
}));

vi.mock("@/bindings", () => ({
  commands: {
    devMapRooms: calls.rooms,
    mapGameRooms: async () => ({ status: "ok", data: {} }),
    mapGaps: calls.gaps,
    devOutlineZones: calls.save,
  },
}));

const LEAF = "dungeons/fake-keep/room-02-fake-hall";

const ok = (data: unknown) => ({ status: "ok", data });

/** The map's version, new for each test. */
let version = 700;

/** A square from `left` to `right`, 10 m deep. */
const box = (left: number, right: number) => [
  [left, 0],
  [right, 0],
  [right, 10],
  [left, 10],
];

/** Zone `part` of the hall, from `left` to `right`, on `floor`. */
const zone = (part: string, left: number, right: number, floor = "1F") => ({
  map: "FakeKeep",
  room: 2,
  part,
  leaf: LEAF,
  drawn: true,
  part_name: null,
  outline: [box(left, right)],
  heights: [[1, 1, 1, 1]],
  height: 1,
  floor,
});

beforeEach(() => {
  version++;
  useUi.setState({ mapThree: true });
  calls.rooms.mockResolvedValue(
    ok({
      rooms: [zone("b", 0, 10), zone("c", 12, 20), zone("d", 0, 9, "2F")],
      links: [],
    }),
  );
  // The first takes the 2 m between them, and the second nothing.
  const grown = {
    rings: [box(0, 12)],
    heights: [[1, 1, 1, 1]],
    at: [6, 1, 5],
    off: 0,
  };
  calls.gaps.mockResolvedValue(
    ok({ at: "gaps", each: [1, 0], outlines: [grown, null] }),
  );
  const none = { checks: 0, switches: 0, exits: 0 };
  const sorted = { joined: none, left: none, unplaced: [], floorless: [] };
  calls.save.mockResolvedValue(ok({ ...sorted, edit: version, version }));
  vi.stubGlobal("fetch", async () => ({
    ok: true,
    arrayBuffer: async () => new Float32Array([11, 1, 5, 1, 1, 1, 1]).buffer,
  }));
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  vi.unstubAllGlobals();
  useShell.setPath("pages", undefined);
});

test("Close gaps reads the floor's zones and saves those that grow", async () => {
  openPaint("gaps");
  await showPaint({ version, beside: <PaintCard /> });
  await waitFor(() => expect(paintNow()?.gaps).toHaveLength(1));
  const [, , zones, wide, fill] = calls.gaps.mock.calls[0] ?? [];
  expect(zones).toHaveLength(2);
  expect([wide, fill]).toEqual([3, 20]);
  fireEvent.click(screen.getByRole("button", { name: "Close gaps" }));
  await waitFor(() => expect(paintNow()).toBeUndefined());
  expect(calls.save).toHaveBeenCalledTimes(1);
  const [saved] = calls.save.mock.calls[0] ?? [];
  expect(saved).toHaveLength(1);
  expect(saved[0]).toMatchObject({ zone: "b", outline: { leaf: LEAF } });
  expect(toasts()[0]?.text).toContain("Closed the gaps of 1 zone");
});

test("a changed slider reads them again", async () => {
  openPaint("gaps");
  await showPaint({ version, beside: null });
  await waitFor(() => expect(paintNow()?.gaps).toHaveLength(1));
  setPaint({ fill: 5 });
  await waitFor(() => expect(calls.gaps).toHaveBeenCalledTimes(2));
  expect(calls.gaps.mock.calls[1]?.[4]).toBe(5);
});
