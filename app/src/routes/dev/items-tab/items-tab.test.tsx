import { fireEvent, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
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
