import {
  act,
  cleanup,
  fireEvent,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands, type DevRooms } from "@/bindings";
import { useChecks } from "@/stores/checks";
import { useShell } from "@/stores/shell";
import {
  card,
  HALL,
  mock,
  ok,
  panel,
  ROOMS,
  shown,
  unfolded,
} from "@/test/room-card";

beforeEach(unfolded);

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  useChecks.setState({ picked: null });
  useShell.setPath("pages.outline", undefined);
  useShell.setPath("pages.cardFolds", undefined);
});

const LINK = "the link to Fake Stair by walk";

test("a moved room's card shows a pair once, ticked both ways, and counts what's unreviewed", async () => {
  mock();
  card(panel(1));
  expect(await screen.findByText("2 unreviewed")).toBeTruthy();
  expect(
    screen
      .getByRole("checkbox", { name: `Both ways: ${LINK}` })
      .getAttribute("aria-checked"),
  ).toBe("true");
  screen.getByText("from Fake Ledge");
  expect(screen.queryByText(/from 3/)).toBeNull();
});

test("a rule that doesn't read is marked, and saves once it does", async () => {
  mock();
  const change = vi
    .spyOn(commands, "devChangeLink")
    .mockImplementation(() => ok(null));
  const reload = vi.fn();
  card(panel(2, reload));
  const needs = await screen.findByRole("textbox", {
    name: `Needs of ${LINK}`,
  });
  const form = needs.closest("form");
  if (!form) throw new Error("no form");
  const saveButton = within(form).getByRole("button", { name: "Save" });
  fireEvent.change(needs, { target: { value: "fake" } });
  expect(await within(form).findByRole("alert")).toBeTruthy();
  expect(form.hasAttribute("data-refused")).toBe(true);
  expect(saveButton.hasAttribute("disabled")).toBe(true);
  fireEvent.change(needs, { target: { value: "hookshot" } });
  await waitFor(() => expect(within(form).queryByRole("alert")).toBeNull());
  fireEvent.click(saveButton);
  await waitFor(() => expect(reload).toHaveBeenCalled());
  expect(change).toHaveBeenCalledWith(
    { leaf: HALL, from: "a", to: 3, to_part: "a", via: "walk" },
    { needs: { chips: [], rest: "hookshot" }, why: "" },
    "paired",
  );
});

test("the rule box offers the place's words, and Tab takes one", async () => {
  mock();
  card(panel(3));
  const needs = await screen.findByRole("textbox", {
    name: `Needs of ${LINK}`,
  });
  fireEvent.change(needs, { target: { value: "bombs or ho" } });
  const list = await screen.findByRole("list", {
    name: `Words for Needs of ${LINK}`,
  });
  expect(within(list).getByText("hookshot")).toBeTruthy();
  fireEvent.keyDown(needs, { key: "Tab" });
  expect((needs as HTMLInputElement).value).toBe("bombs or hookshot");
});

test("a check fetched from the zone has no zone to pick, and a button to delete it", async () => {
  const rooms = ROOMS.rooms.map((r) => ({
    ...r,
    rules: r.rules.map((c) => ({ ...c, fetched: true })),
  }));
  mock({ ...ROOMS, rooms });
  const gone = vi
    .spyOn(commands, "devDropFetched")
    .mockImplementation(() => ok(null));
  card(panel(40));
  const drop = await screen.findByRole("button", {
    name: "Delete the fetch of check 1",
  });
  expect(screen.queryByRole("combobox", { name: /check 1/ })).toBeNull();
  fireEvent.click(drop);
  await waitFor(() => expect(gone).toHaveBeenCalledTimes(1));
  expect(gone.mock.calls[0]).toEqual([ROOMS.rooms[0]?.leaf, "1", "a"]);
});

test("a check's box shows its kind's need, and a rule typed with its why replaces it", async () => {
  mock();
  const set = vi
    .spyOn(commands, "devSetCheck")
    .mockImplementation(() => ok(null));
  card(panel(4));
  const needs = await screen.findByRole("textbox", {
    name: "Needs of check 1",
  });
  expect(needs.getAttribute("placeholder")).toBe("sword");
  expect(screen.getByText("Pot")).toBeTruthy();
  fireEvent.change(needs, { target: { value: "hookshot" } });
  const form = needs.closest("form");
  if (!form) throw new Error("no form");
  const saveButton = within(form).getByRole("button", { name: "Save" });
  expect(saveButton.hasAttribute("disabled")).toBe(true);
  fireEvent.change(
    within(form).getByRole("textbox", { name: "Why: Needs of check 1" }),
    { target: { value: "Fake guide, line 3" } },
  );
  await waitFor(() =>
    expect(
      within(form)
        .getByRole("button", { name: "Save" })
        .hasAttribute("disabled"),
    ).toBe(false),
  );
  fireEvent.click(within(form).getByRole("button", { name: "Save" }));
  await waitFor(() =>
    expect(set).toHaveBeenCalledWith(
      HALL,
      "1",
      "a",
      "hookshot",
      "Fake guide, line 3",
      "a",
    ),
  );
});

test("a write the writer refuses says why in the card", async () => {
  mock();
  vi.spyOn(commands, "devDeleteZone").mockImplementation(() =>
    Promise.resolve({
      status: "error" as const,
      error: "zone b: a link names it (2b to 2a)",
    }),
  );
  card(panel(6));
  fireEvent.click(
    await screen.findByRole("button", { name: "Delete Fake Ledge" }),
  );
  expect((await screen.findByRole("alert")).textContent).toContain(
    "a link names it",
  );
});

test("in a place not moved, drawing waits for the move", async () => {
  mock({
    ...ROOMS,
    rooms: ROOMS.rooms.map((r) => ({ ...r, drawn: false })),
  });
  card(panel(7));
  const draw = await screen.findByRole("button", { name: "Draw a zone" });
  expect(draw.hasAttribute("disabled")).toBe(true);
  expect(screen.getByText("Move this place first")).toBeTruthy();
});

/** The hall with its link to the stair needing `needs`. */
const needing = (needs: string): DevRooms => ({
  ...ROOMS,
  links: ROOMS.links.map((l, i) =>
    i === 0
      ? { ...l, line: { ...l.line, needs }, asks: { chips: [], rest: needs } }
      : l,
  ),
});

test("what's typed in a rule stays when its files change on disk, and an untouched box follows them", async () => {
  mock();
  const store = panel(20);
  card(store);
  const box = () =>
    screen.findByRole<HTMLInputElement>("textbox", {
      name: `Needs of ${LINK}`,
    });
  const why = () =>
    screen.findByRole<HTMLInputElement>("textbox", {
      name: `Why: Needs of ${LINK}`,
    });
  const saved = (version: number, needs: string) => {
    mock(needing(needs));
    act(() => store.setState({ dev: panel(version).getState().dev }));
  };
  await box();
  saved(21, "bow");
  await waitFor(async () => expect((await box()).value).toBe("bow"));
  fireEvent.change(await box(), { target: { value: "bow or hook" } });
  fireEvent.change(await why(), { target: { value: "Fake guide" } });
  const typing = await box();
  saved(22, "hookshot");
  await waitFor(() => expect(commands.devMapRooms).toHaveBeenCalledTimes(3));
  await act(async () => {});
  expect(await box()).toBe(typing);
  expect(typing.value).toBe("bow or hook");
  expect((await why()).value).toBe("Fake guide");
});

test("a rule saved shows as the file has it", async () => {
  mock();
  vi.spyOn(commands, "devChangeLink").mockImplementation(() => ok(null));
  const reload = vi.fn();
  const store = panel(23, reload);
  card(store);
  const needs = await screen.findByRole<HTMLInputElement>("textbox", {
    name: `Needs of ${LINK}`,
  });
  fireEvent.change(needs, { target: { value: "bow  or hookshot" } });
  const form = needs.closest("form");
  if (!form) throw new Error("no form");
  fireEvent.click(within(form).getByRole("button", { name: "Save" }));
  await waitFor(() => expect(reload).toHaveBeenCalled());
  mock(needing("bow or hookshot"));
  act(() => store.setState({ dev: panel(24).getState().dev }));
  await waitFor(() =>
    expect(
      screen.getByRole<HTMLInputElement>("textbox", {
        name: `Needs of ${LINK}`,
      }).value,
    ).toBe("bow or hookshot"),
  );
});

test("what's typed in a place not moved stays when its entry moves down the file", async () => {
  const today = (line: number): DevRooms => ({
    rooms: ROOMS.rooms.map((r) => ({ ...r, drawn: false })),
    links: ROOMS.links.map((l) => ({
      ...l,
      line: { ...l.line, at: { ...l.line.at, line } },
    })),
  });
  mock(today(1));
  const store = panel(30);
  card(store, "a");
  const boxes = () =>
    screen.findAllByRole<HTMLInputElement>("textbox", {
      name: "Needs of the link",
    });
  const [box] = await boxes();
  if (!box) throw new Error("no way in");
  fireEvent.change(box, { target: { value: "bow or hook" } });
  mock(today(9));
  act(() => store.setState({ dev: panel(31).getState().dev }));
  await waitFor(() => expect(commands.devMapRooms).toHaveBeenCalledTimes(2));
  await act(async () => {});
  expect((await boxes())[0]?.value).toBe("bow or hook");
});

/** The box of the name of the part a card shows. */
const nameBox = () =>
  screen.findByRole<HTMLInputElement>("textbox", {
    name: /^Name of this (room|piece)$/,
  });

test("a part named in its file shows the name", async () => {
  mock();
  const store = panel(40);
  card(store);
  expect((await nameBox()).value).toBe("");
  const [hall, ...others] = ROOMS.rooms;
  if (!hall) throw new Error("no hall");
  mock({
    ...ROOMS,
    rooms: [{ ...hall, part_name: "Fake Nave" }, ...others],
  });
  act(() => store.setState({ dev: panel(41).getState().dev }));
  await waitFor(async () => expect((await nameBox()).value).toBe("Fake Nave"));
});

test("a name typed for one part isn't carried to the next", async () => {
  mock();
  const store = panel(42);
  const { rerender } = card(store);
  fireEvent.change(await nameBox(), { target: { value: "Fake Nave" } });
  rerender(shown(store, "b"));
  expect((await nameBox()).value).toBe("Fake Ledge");
});
