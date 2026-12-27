import { afterEach, expect, test, vi } from "vitest";
import { commands } from "@/bindings";
import { field, state } from "@/features/map-view/fixture";
import { createPanel } from "@/features/map-view/panel-store";
import { otherRooms, shareZone } from "@/features/map-view/zone-ages";
import { toast, toasts } from "@/lib/toast";
import { HALL, ok, part } from "@/test/room-card";

afterEach(() => {
  vi.restoreAllMocks();
  for (const t of toasts()) toast.dismiss(t.id);
});

/** A panel on the field's child map, its logic at `version`, the adult's
 * holding a zone named `name`. */
function child(version: number, name: string) {
  vi.spyOn(commands, "devMapRooms").mockImplementation((map) =>
    ok({
      rooms:
        map === "FakeField_Adult"
          ? [part(1, "b", HALL, { part_name: name })]
          : [],
      links: [],
    }),
  );
  return createPanel({
    dev: {
      on: true,
      undealt: new Set(),
      pinned: new Set(),
      logic: { disk: true, error: null, rules: {}, version },
    },
    state: state({
      areas: [field({ maps: ["FakeField_Child", "FakeField_Adult"] })],
    }),
    level: { area: "FakeField", age: 0, floor: null },
  });
}

const share = (version: number) => {
  const none = { checks: 0, switches: 0, exits: 0 };
  return vi.spyOn(commands, "devShareZone").mockImplementation(() =>
    ok({
      joined: none,
      left: none,
      unplaced: [],
      floorless: [],
      edit: 1,
      version,
    }),
  );
};

const ledge = part(2, "c", HALL, { part_name: "Fake Ledge" });

test("a zone made of both ages says so, and when the other map's own took its shape", async () => {
  const saved = share(401);
  await shareZone(child(401, "Fake Pond"), ledge, true);
  expect(saved).toHaveBeenCalledWith(HALL, "c", true);
  expect(toasts()[0]?.text).toBe("Fake Ledge is on both ages' maps");
  share(402);
  await shareZone(child(402, "Fake Ledge"), ledge, true);
  expect(toasts()[0]?.text).toBe(
    "Fake Ledge is on both ages' maps. The adult map's own Fake Ledge took its shape",
  );
});

test("the other age's rooms are read, and none where one map does for both", async () => {
  const panel = child(403, "New Zone 4");
  const other = await otherRooms(panel.getState());
  expect(other?.age).toBe("adult");
  expect(other?.rooms.map((r) => r.part_name)).toEqual(["New Zone 4"]);
  panel.setState({ state: state({ areas: [field()] }) });
  expect(await otherRooms(panel.getState())).toBeNull();
});
