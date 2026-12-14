import { fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { Dev } from "@/routes/dev/dev";
import { useUi } from "@/stores/ui";
import { devActors, devWarp, game } from "@/test/dev-game";
import { fakeGame, openTab, renderReady } from "@/test/dev-window";

vi.mock("@/bindings", async () => (await import("@/test/dev-game")).bindings);
vi.mock(
  "@tauri-apps/api/window",
  async () => (await import("@/test/dev-game")).fakeWindow,
);

fakeGame();

// The fake game loads no live actor: show every placement.
beforeEach(() => useUi.setPath("dev.actors.show", "all"));

test("Actors in Map says a placement's check first, the actor after it, and searches by it", async () => {
  devActors.mockImplementationOnce((_map: string) =>
    Promise.resolve({
      status: "ok" as const,
      data: [
        {
          actor: "Obj_FakeGrass",
          hash: "4711",
          label: null,
          check: "FK Fake House Grass 3",
          pos: [0, 0, 0],
        },
      ],
    }),
  );
  await renderReady();
  await openTab("Actors");
  const list = await screen.findByRole("list", {
    name: "Actors in FakeHill_Child",
  });
  const text = await vi.waitFor(() => {
    const li = within(list).getByRole("listitem");
    return [...li.querySelectorAll('button[aria-label^="Warp"] span')].map(
      (span) => span.textContent,
    );
  });
  expect(text).toEqual(["FK Fake House Grass 3", "Obj_FakeGrass"]);
  fireEvent.change(screen.getByRole("textbox", { name: "Search actors" }), {
    target: { value: "471" },
  });
  expect(within(list).getAllByRole("listitem")).toHaveLength(1);
});

test("Actors in Map lists the map's actors, and search narrows them", async () => {
  await renderReady();
  await openTab("Actors");
  const list = await screen.findByRole("list", {
    name: "Actors in FakeHill_Child",
  });
  expect(devActors).toHaveBeenCalledWith("FakeHill_Child");
  expect(await within(list).findByText("Field_000")).toBeTruthy();
  expect(within(list).getByText("#2")).toBeTruthy();
  expect(within(list).getAllByRole("listitem")).toHaveLength(3);
  const search = screen.getByRole("textbox", { name: "Search actors" });
  fireEvent.change(search, { target: { value: "npc" } });
  expect(within(list).getAllByRole("listitem")).toHaveLength(1);
  fireEvent.change(search, { target: { value: "field_0" } });
  expect(within(list).getAllByRole("listitem")).toHaveLength(1);
  // Its tag counts over the whole map, so the search keeps its label.
  expect(within(list).getByText("Field_000")).toBeTruthy();
});

test("a click on an actor warps to the picked spot, Auto until a pick, which the lead opens", async () => {
  await renderReady();
  await openTab("Actors");
  const npc = await screen.findByRole("button", { name: "Warp beside Npc_A" });
  fireEvent.click(npc);
  expect(devWarp).toHaveBeenLastCalledWith("1", "auto");
  expect((await screen.findByRole("status")).textContent).toBe(
    "warped beside 1",
  );
  // The lead only shows the spot: its click opens the menu, and a pick
  // there warps nowhere.
  fireEvent.click(screen.getByRole("button", { name: "Side: Auto" }));
  const menu = await screen.findByRole("menu");
  const items = within(menu).getAllByRole("menuitem");
  expect(items.map((i) => i.textContent)).toEqual([
    "AutoWhere Link can use it, else the first spot in bounds",
    "FrontIn front of it, the side it opens from",
    "BackBehind it",
    "LeftOn its left",
    "RightOn its right",
    "TopOn its top face",
    "BelowOn the floor under it",
  ]);
  const calls = devWarp.mock.calls.length;
  fireEvent.click(within(menu).getByRole("menuitem", { name: /^Back/ }));
  expect(devWarp).toHaveBeenCalledTimes(calls);
  expect(screen.getByRole("button", { name: "Side: Back" })).toBeTruthy();
  fireEvent.click(npc);
  expect(devWarp).toHaveBeenLastCalledWith("1", "back");
  useUi.setPath("warpSpot", "auto");
});

test("without a map the list waits for one", async () => {
  game.state = undefined;
  render(<Dev />);
  fireEvent.click(await screen.findByRole("tab", { name: "Actors" }));
  expect(await screen.findByText("Waiting for the map")).toBeTruthy();
  expect(devActors).not.toHaveBeenCalled();
});

/** The actor list, once read. */
async function mapActors() {
  await renderReady();
  await openTab("Actors");
  const list = await screen.findByRole("list", {
    name: "Actors in FakeHill_Child",
  });
  await within(list).findByText("Field_000");
  return list;
}

const rowNames = (list: HTMLElement) =>
  within(list)
    .getAllByRole("listitem")
    .map(
      (li) => li.querySelector('button[aria-label^="Warp"] span')?.textContent,
    );

test("a map actor's star saves its placement and lists it under Starred", async () => {
  await mapActors();
  expect(screen.queryByRole("list", { name: "Starred actors" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Star Npc_A" }));
  expect(useUi.getPath("dev.stars.actors")).toEqual(["1"]);
  const starred = screen.getByRole("list", { name: "Starred actors" });
  expect(rowNames(starred)).toEqual(["Npc_A"]);
  fireEvent.click(
    screen.getAllByRole("button", { name: "Unstar Npc_A" })[0] as HTMLElement,
  );
  expect(useUi.getPath("dev.stars.actors")).toEqual([]);
});

test("a star kept for another map's placement shows nothing here and stays saved", async () => {
  useUi.setPath("dev.stars.actors", ["999"]);
  await mapActors();
  expect(screen.queryByRole("list", { name: "Starred actors" })).toBeNull();
  expect(useUi.getPath("dev.stars.actors")).toEqual(["999"]);
});

test("Refresh puts the nearest first, each row with its distance", async () => {
  const list = await mapActors();
  fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
  await vi.waitFor(() => expect(within(list).getByText("1.0 m")).toBeTruthy());
  expect(
    within(list)
      .getAllByRole("listitem")
      .map((li) =>
        [...li.querySelectorAll('button[aria-label^="Warp"] span')].map(
          (span) => span.textContent,
        ),
      ),
  ).toEqual([
    ["Obj_A", "#2", "1.0 m"],
    ["Obj_A", "Field_000", "5.0 m"],
    ["Npc_A", "10.0 m"],
  ]);
});

test("the search is kept in the view", async () => {
  await renderReady();
  await openTab("Actors");
  fireEvent.change(screen.getByRole("textbox", { name: "Search actors" }), {
    target: { value: "npc" },
  });
  expect(useUi.getPath("dev.actors.query")).toBe("npc");
});
