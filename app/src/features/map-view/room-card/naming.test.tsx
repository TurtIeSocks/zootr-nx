import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands } from "@/bindings";
import { PanelContext } from "@/features/map-view/panel-store";
import { roomKey } from "@/features/map-view/rooms-data";
import { useShell } from "@/stores/shell";
import { DraftMap } from "@/test/draft-map";
import { press } from "@/test/map-points";
import { card, MAP, mock, panel, unfolded } from "@/test/room-card";

const undo = vi.fn(() =>
  Promise.resolve({ status: "ok" as const, data: null }),
);

beforeEach(() => {
  unfolded();
  mock();
  vi.spyOn(commands, "devUndo").mockImplementation(undo);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  undo.mockClear();
  useShell.setPath("pages", undefined);
});

/** The name box of the ledge's card, beside the map's keys. */
async function box(version: number) {
  const store = panel(version);
  render(
    <PanelContext value={store}>
      <DraftMap />
    </PanelContext>,
  );
  card(store, "b");
  const name = { name: /^Name of this/ };
  return (await screen.findByRole("textbox", name)) as HTMLInputElement;
}

test("a zone just drawn has its name selected to type over, the undo keys still the map's until then", async () => {
  const key = roomKey({ map: MAP, room: 2, part: "b" });
  useShell.setPath("pages.naming", key);
  const name = await box(901);
  expect(document.activeElement).toBe(name);
  expect([name.selectionStart, name.selectionEnd]).toEqual([0, 10]);
  expect(useShell.getState().pages?.naming).toBeUndefined();
  press({}, name);
  await vi.waitFor(() => expect(undo).toHaveBeenCalledTimes(1));
  fireEvent.change(name, { target: { value: "Fake Shelf" } });
  press({}, name);
  expect(undo).toHaveBeenCalledTimes(1);
});

test("any other zone's card leaves the cursor where it is, and its name box keeps its keys", async () => {
  const name = await box(902);
  expect(document.activeElement).not.toBe(name);
  press({}, name);
  expect(undo).not.toHaveBeenCalled();
});
