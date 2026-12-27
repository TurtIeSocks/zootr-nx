import {
  act,
  cleanup,
  fireEvent,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { DevRoom } from "@/bindings";
import { closeCard } from "@/features/map-view/dev-picks";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";
import { card, mock, panel, ROOMS, shown, unfolded } from "@/test/room-card";

beforeEach(unfolded);

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  useChecks.setState({ picked: null });
  useShell.setPath("pages.outline", undefined);
  useShell.setPath("pages.cardFolds", undefined);
});

const outline = () => useShell.getState().pages?.outline;
const picked = () => useChecks.getState().picked;

/** The rooms, the ledge outlined on `floor`. */
const outlined = (floor: string) => ({
  ...ROOMS,
  rooms: ROOMS.rooms.map((r) =>
    r.part === "b"
      ? {
          ...r,
          floor,
          label: [2.5, 1.5] as [number, number],
          outline: [
            [
              [1, 1],
              [3, 1],
              [3, 3],
            ],
          ] as DevRoom["outline"],
        }
      : r,
  ),
});

test("Draw a zone starts one in the room, says how, and Cancel drops it", async () => {
  mock();
  card(panel(10));
  fireEvent.click(await screen.findByRole("button", { name: "Draw a zone" }));
  expect(outline()).toMatchObject({ zone: null, floor: "1F", ring: [] });
  await screen.findByText(/the first to close and save it/);
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  expect(outline()).toBeUndefined();
});

test("a zone with no outline is drawn from its room's card, on its own, and the draft goes with the card", async () => {
  mock();
  const view = card(panel(11));
  fireEvent.click(
    await screen.findByRole("button", { name: "Outline Fake Ledge" }),
  );
  expect(outline()).toMatchObject({ zone: "b", ring: [] });
  expect(picked()).toMatch(/#2:b$/);
  view.rerender(shown(panel(11), "b"));
  await screen.findByRole("region", { name: "Outline" });
  act(closeCard);
  view.unmount();
  expect(outline()).toBeUndefined();
});

test("an outlined zone's card says how to change it on the map, with the way back to its room", async () => {
  mock(outlined("1F"));
  card(panel(12), "b");
  await screen.findByText(/drag a corner to move it, or a dot between two/);
  expect(screen.queryByRole("button", { name: /outline/i })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "To Fake Hall" }));
  expect(picked()).toMatch(/#2:a$/);
});

test("a zone outlined on another floor offers the way there", async () => {
  mock(outlined("B1"));
  const store = panel(13);
  card(store, "b");
  fireEvent.click(await screen.findByRole("button", { name: "Go to B1" }));
  expect(outline()).toBeUndefined();
  await waitFor(() =>
    expect(useShell.getState().pages?.outline).toBeUndefined(),
  );
});
