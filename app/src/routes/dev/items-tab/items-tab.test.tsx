import { fireEvent, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { TITLES } from "@/lib/items/layout";
import { devClick, devItems } from "@/test/dev-game";
import { fakeGame, openTab, renderReady } from "@/test/dev-window";

vi.mock("@/bindings", async () => (await import("@/test/dev-game")).bindings);
vi.mock(
  "@tauri-apps/api/window",
  async () => (await import("@/test/dev-game")).fakeWindow,
);

fakeGame();

const tile = (label: string) =>
  screen.findByRole("button", { name: new RegExp(`^${label}`) });

test("Items shows the grid as the game holds it", async () => {
  await renderReady();
  await openTab("Items");
  expect(await tile("Hookshot")).toBeTruthy();
  expect(devItems).toHaveBeenCalled();
});

test("a click writes the game at once and shows the grid it leaves", async () => {
  await renderReady();
  await openTab("Items");
  fireEvent.click(await tile("Hookshot"));
  await vi.waitFor(() => expect(devClick).toHaveBeenCalledWith(0, "up"));
  fireEvent.contextMenu(await tile("Hookshot"));
  await vi.waitFor(() => expect(devClick).toHaveBeenLastCalledWith(0, "down"));
});

test("the grid is one column with every section in it once", async () => {
  await renderReady();
  await openTab("Items");
  const column = (await tile("Hookshot")).closest("section")?.parentElement;
  const titles = [...(column?.querySelectorAll("h3") ?? [])].map(
    (h) => h.textContent,
  );
  // Bosses is the goal builder's alone, never in the tracker's layout.
  const laid = Object.entries(TITLES).filter(([s]) => s !== "Bosses");
  expect(titles.sort()).toEqual(laid.map(([, t]) => t).sort());
});

test("the tiles draw the dump's icons once the app has built them", async () => {
  await renderReady();
  await openTab("Items");
  const tileImg = async () => (await tile("Hookshot")).querySelector("img");
  await vi.waitFor(async () => expect(await tileImg()).toBeTruthy());
  expect((await tileImg())?.getAttribute("src")).toContain("Hookshot.png");
});
