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
import { SlotPicker } from "@/play/slot-picker";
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
    { slot: 0, label: "Slot 0", played: 117, saved: AT + 35_000 },
    { slot: 5, label: "Slot 5", played: 7_246, saved: AT },
  ],
  shown: 5,
};

const row = runRow({ id: "fake-run", started: 1 }, { state: "started" });

test("it shows the slot progress reads and picks another", async () => {
  vi.spyOn(commands, "runSlots").mockResolvedValue({
    status: "ok",
    data: SLOTS,
  });
  const pick = vi
    .spyOn(commands, "runPickSlot")
    .mockResolvedValue({ status: "ok", data: null });
  vi.spyOn(commands, "runs").mockResolvedValue({ status: "ok", data: [row] });
  render(<SlotPicker row={row} />);
  const trigger = await screen.findByRole("button", {
    name: "Showing: Slot 5 · 2:00:46 · saved Dec 10 00:01",
  });
  fireEvent.pointerDown(trigger, { button: 0, ctrlKey: false });
  const [most, zero, five] = await screen.findAllByRole("menuitemradio");
  const items = [most, zero, five].filter((i) => i !== undefined);
  expect(items.map((i) => i.textContent)).toEqual([
    "The most played slot",
    expect.stringMatching(/^Slot 0 · 0:01:57 · saved /),
    "Slot 5 · 2:00:46 · saved Dec 10 00:01",
  ]);
  expect(most?.getAttribute("aria-checked")).toBe("true");
  if (zero) fireEvent.click(zero);
  await waitFor(() => expect(pick).toHaveBeenCalledWith("fake-run", 0));
});

test("a run with no save shows no picker", async () => {
  const slots = vi
    .spyOn(commands, "runSlots")
    .mockResolvedValue({ status: "ok", data: { slots: [], shown: null } });
  const { container } = render(<SlotPicker row={row} />);
  await waitFor(() => expect(slots).toHaveBeenCalled());
  expect(container.textContent).toBe("");
});
