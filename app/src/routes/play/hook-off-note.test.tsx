import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { commands } from "@/bindings";
import { RequestProvider } from "@/lib/request-provider";
import { HookOffNote } from "@/routes/play/hook-off-note";

vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {},
  invoke: vi.fn(),
}));

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("a target whose last run crashed says the hook is off and turns it back on", async () => {
  const turn = vi
    .spyOn(commands, "turnHookOn")
    .mockResolvedValue({ status: "ok", data: null });
  vi.spyOn(commands, "status").mockResolvedValue({
    status: "ok",
    data: { game: true, targets: [] },
  });
  render(
    <RequestProvider>
      <HookOffNote name="FakeTarget" />
    </RequestProvider>,
  );
  expect(screen.getByText(/FakeTarget's last run crashed/)).toBeTruthy();
  fireEvent.click(
    screen.getByRole("button", { name: "Turn the hook back on" }),
  );
  await waitFor(() => expect(turn).toHaveBeenCalledWith("FakeTarget"));
});
