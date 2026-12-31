import { cleanup, render } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import type { Area, MapState, Pin } from "@/bindings";
import { field, pin, room, roomed } from "@/features/map-view/fixture";
import { MapSvg } from "@/features/map-view/map-svg";
import type { Box, Level } from "@/lib/map/levels";
import { row } from "@/routes/checks/fixture";

afterEach(cleanup);

const every = roomed();

/** Draws `area` at `level`, with `at` as its only check, and says how big
 * its pin is against the longer side of the map in view. */
const drawn = (state: MapState, area: Area, level: Level, at: Pin) => {
  const rows = [row(at.hash, area.label, "Chest")];
  const { container } = render(
    <MapSvg
      state={state}
      rows={rows}
      all={rows}
      doors={[]}
      level={level}
      area={area}
      frame={area.frame as Box}
      pictures={area.pictures}
      onMissing={() => {}}
      onLevel={() => {}}
      picked={null}
      onPick={() => {}}
      hints={[]}
      zoomBy={{ current: null }}
    />,
  );
  const r = container.querySelector("g[data-pin] circle")?.getAttribute("r");
  if (!r) throw new Error(`no pin on ${area.name}`);
  const frame = area.frame as Box;
  return Number(r) / Math.max(frame[2], frame[3]);
};

/** A plan's frame is its floor whole, so the share that reads well over the
 * game's own art leaves its checks a dot on a bare floor. A room taller than
 * wide has the same problem the other way round. */
test("a plan's checks take a bigger share of its map, whatever shape its room is", () => {
  const art = drawn(
    every,
    field(),
    { area: "FakeField", age: 0 as const, floor: null },
    pin("1", "FakeField_Child", 10, 10),
  );
  const at: Level = { area: room().name, age: 0 as const, floor: "1F" };
  const inRoom = pin("6", "FakeField_Child", 150, 90, "1F", room().name);
  const tall: Area = { ...room(), frame: [140, 80, 12, 34] };
  const wide = drawn(every, room(), at, inRoom);
  const narrow = drawn(
    {
      ...every,
      areas: every.areas.map((a) => (a.name === tall.name ? tall : a)),
    },
    tall,
    at,
    inRoom,
  );
  expect(wide).toBeGreaterThan(art);
  expect(narrow).toBeCloseTo(wide, 6);
});
