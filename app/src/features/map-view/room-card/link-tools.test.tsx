import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands } from "@/bindings";
import { useShell } from "@/stores/shell";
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

beforeEach(unfolded);

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  useShell.setPath("pages.cardFolds", undefined);
});

test("only a link whose arrow was placed has a reset, which gives the map its place back", async () => {
  const walk = link([2, "b", HALL], [2, "a"], "walk", "always");
  mock({
    rooms: [part(2, "a", HALL), part(2, "b", HALL)],
    links: [
      {
        ...walk,
        ends: [
          [0, 0],
          [1, 1],
        ],
      },
      { ...walk, via: "drop" },
    ],
  });
  const place = vi
    .spyOn(commands, "devPlaceLink")
    .mockImplementation(() => ok({ edit: 1, what: "link change", version: 1 }));
  card(panel(601), "b");
  const resets = await screen.findAllByRole("button", {
    name: /^Reset the arrow of the link .* by walk$/,
  });
  expect(resets).toHaveLength(1);
  expect(
    screen.queryByRole("button", { name: /^Reset the arrow .* by drop$/ }),
  ).toBeNull();
  fireEvent.click(resets[0] as HTMLElement);
  await waitFor(() =>
    expect(place).toHaveBeenCalledExactlyOnceWith(
      { leaf: HALL, from: "b", to: 2, to_part: "a", via: "walk" },
      null,
    ),
  );
});
