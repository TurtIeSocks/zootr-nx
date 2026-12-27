import {
  cleanup,
  fireEvent,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands } from "@/bindings";
import { roomKey } from "@/features/map-view/rooms-data";
import { useShell } from "@/stores/shell";
import { card, HALL, MAP, mock, ok, panel, unfolded } from "@/test/room-card";

beforeEach(unfolded);

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  useShell.setPath("pages.linking", undefined);
  useShell.setPath("pages.cardFolds", undefined);
});

test("a new link asks for its rule and no way, which the rule says", async () => {
  mock();
  const add = vi
    .spyOn(commands, "devAddLink")
    .mockImplementation(() => ok({ version: 1 } as never));
  useShell.setPath("pages.linking", {
    from: roomKey({ map: MAP, room: 2, part: "b" }),
    to: "3:a",
  });
  card(panel(401), "b");
  const needs = await screen.findByRole("textbox", {
    name: "Needs of the new link",
  });
  expect(screen.queryByRole("combobox", { name: /^Way of/ })).toBeNull();
  fireEvent.click(
    screen.getByRole("checkbox", { name: "The new link goes both ways" }),
  );
  fireEvent.change(needs, { target: { value: "dive" } });
  const form = needs.closest("form");
  if (!form) throw new Error("no form");
  fireEvent.click(within(form).getByRole("button", { name: "Save" }));
  await waitFor(() =>
    expect(add).toHaveBeenCalledWith(
      { leaf: HALL, from: "b", to: 3, to_part: "a", via: "walk" },
      { chips: [], rest: "dive" },
      "",
      false,
    ),
  );
  await waitFor(() =>
    expect(useShell.getState().pages?.linking).toBeUndefined(),
  );
});
