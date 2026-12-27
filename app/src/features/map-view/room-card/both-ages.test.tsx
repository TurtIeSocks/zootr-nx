import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands, type DevRooms } from "@/bindings";
import { useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";
import {
  card,
  HALL,
  link,
  mock,
  ok,
  panel,
  part,
  unfolded,
} from "@/test/room-card";

/** The hall and its ledge, the ledge of both ages or not, with a swim
 * between the two. */
const hall = (zone: boolean | null, swim: boolean | null): DevRooms => ({
  rooms: [
    part(2, "a", HALL),
    part(2, "b", HALL, { part_name: "Fake Ledge", both_ages: zone }),
  ],
  links: [
    { ...link([2, "b", HALL], [2, "a"], "swim", "swim"), both_ages: swim },
  ],
});

const SORTED = {
  joined: { checks: 0, switches: 0, exits: 0 },
  left: { checks: 0, switches: 0, exits: 0 },
  unplaced: [],
  floorless: [],
  edit: 1,
  version: 1,
};

beforeEach(unfolded);

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  useShell.setPath("pages.cardFolds", undefined);
  useUi.setState({ mapBothAges: false });
});

test("a zone's card makes it of both ages, and the next zone drawn is too", async () => {
  mock(hall(false, null));
  const share = vi
    .spyOn(commands, "devShareZone")
    .mockImplementation(() => ok(SORTED));
  card(panel(301), "b");
  const box = await screen.findByRole("checkbox", { name: "Both ages" });
  expect(box.getAttribute("aria-checked")).toBe("false");
  fireEvent.click(box);
  await waitFor(() => expect(share).toHaveBeenCalledWith(HALL, "b", true));
  expect(useUi.getState().mapBothAges).toBe(true);
});

test("a zone of a map for both ages has no switch, nor has a link to it", async () => {
  mock(hall(null, null));
  card(panel(302), "b");
  await screen.findByRole("checkbox", { name: /^Both ways/ });
  expect(screen.queryByRole("checkbox", { name: /^Both ages/ })).toBeNull();
});

test("a link's box makes each age's its own", async () => {
  mock(hall(true, true));
  const ages = vi
    .spyOn(commands, "devSetAges")
    .mockImplementation(() => ok(null));
  card(panel(303), "b");
  const box = await screen.findByRole("checkbox", { name: /^Both ages: / });
  expect(box.getAttribute("aria-checked")).toBe("true");
  fireEvent.click(box);
  await waitFor(() =>
    expect(ages).toHaveBeenCalledWith(
      { leaf: HALL, from: "b", to: 2, to_part: "a", via: "swim" },
      false,
    ),
  );
});
