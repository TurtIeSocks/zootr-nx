import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands, type RunSlots } from "@/bindings";
import { SlotPicker } from "@/routes/play/slot-picker";
import { runRow } from "@/test/fixtures";

beforeEach(() => mockIPC(() => {}));
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearMocks();
});

const AT = new Date(2026, 11, 10, 0, 1).getTime() / 1000;

const SLOTS: RunSlots = {
  slots: [
    { slot: 2, label: "Slot 2", played: 6_641, saved: AT - 600 },
    { slot: 5, label: "Slot 5", played: 7_246, saved: AT },
  ],
  latest: 5,
  shown: 5,
};

const row = runRow({ id: "fake-run", started: 1 }, { state: "started" });

test("Latest leads and is the default, and an earlier slot is only viewed", async () => {
  vi.spyOn(commands, "runSlots").mockResolvedValue({
    status: "ok",
    data: SLOTS,
  });
  const view = vi.spyOn(commands, "runViewSlot").mockResolvedValue(undefined);
  vi.spyOn(commands, "runs").mockResolvedValue({ status: "ok", data: [row] });
  const { unmount } = render(<SlotPicker row={row} />);
  const trigger = await screen.findByRole("button", {
    name: "Latest: Slot 5 · 2:00:46 · saved Dec 10 00:01",
  });
  fireEvent.pointerDown(trigger, { button: 0, ctrlKey: false });
  const items = await screen.findAllByRole("menuitemradio");
  expect(items.map((i) => i.textContent)).toEqual([
    "Latest · Slot 5 · 2:00:46 · saved Dec 10 00:01",
    "Slot 2 · 1:50:41 · saved Dec 9 23:51",
  ]);
  expect(items[0]?.getAttribute("aria-checked")).toBe("true");
  if (items[1]) fireEvent.click(items[1]);
  await waitFor(() => expect(view).toHaveBeenCalledWith("fake-run", 2));
  unmount();
  expect(view).toHaveBeenLastCalledWith("fake-run", null);
});

test("a run with no save shows no picker", async () => {
  const slots = vi.spyOn(commands, "runSlots").mockResolvedValue({
    status: "ok",
    data: { slots: [], latest: null, shown: null },
  });
  const { container } = render(<SlotPicker row={row} />);
  await waitFor(() => expect(slots).toHaveBeenCalled());
  expect(container.textContent).toBe("");
});
