import {
  act,
  fireEvent,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { useUi } from "@/stores/ui";
import { devTime, overlayPutDown, padPress } from "@/test/dev-game";
import { fakeGame, renderReady } from "@/test/dev-window";

vi.mock("@/bindings", async () => (await import("@/test/dev-game")).bindings);
vi.mock(
  "@tauri-apps/api/window",
  async () => (await import("@/test/dev-game")).fakeWindow,
);

fakeGame();

const press = (...buttons: Parameters<typeof padPress>[0][]) => {
  for (const b of buttons) act(() => padPress(b));
};
const marked = () => document.querySelector("[data-pad-focus]");

test("A presses the control the controller is on, B shuts what it opened, then the panel", async () => {
  await renderReady();
  screen.getByRole("button", { name: "14:32" }).focus();
  press("a");
  expect(marked()?.textContent).toBe("14:32");
  press("a");
  await screen.findByRole("button", { name: "18:00" });
  // The open popover holds the controller: its first hour is marked.
  press("down");
  expect(marked()?.closest("[data-radix-popper-content-wrapper]")).toBeTruthy();
  press("a");
  expect(devTime).toHaveBeenCalledTimes(1);
  press("b");
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: "18:00" })).toBeNull(),
  );
  expect(overlayPutDown).not.toHaveBeenCalled();
  press("b");
  expect(overlayPutDown).toHaveBeenCalledTimes(1);
});

test("L and R step through the tabs, around the ends", async () => {
  useUi.setPath("dev.tab", "warp");
  await renderReady();
  press("r");
  expect(useUi.getState().dev.tab).toBe("actors");
  press("l", "l");
  expect(useUi.getState().dev.tab).toBe("tests");
});

test("the controller's ring shows from its press until the pointer's", async () => {
  await renderReady();
  press("up");
  expect("pad" in document.documentElement.dataset).toBe(true);
  fireEvent.pointerDown(document.body);
  expect("pad" in document.documentElement.dataset).toBe(false);
});

test("by controller, the mode button lists the mode menu's picks in the panel", async () => {
  await renderReady();
  screen.getByRole("button", { name: "Window mode" }).focus();
  press("a", "a");
  const list = await screen.findByRole("menu", { name: "Window mode" });
  const floating = within(list).getByRole("menuitemcheckbox", {
    name: "Floating",
  });
  expect(floating.getAttribute("aria-checked")).toBe("false");
  fireEvent.click(floating);
  expect(useUi.getState().pop.mode).toBe("floating");
  await waitFor(() =>
    expect(screen.queryByRole("menu", { name: "Window mode" })).toBeNull(),
  );
});
