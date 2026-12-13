import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands } from "@/bindings";
import { BuiltBy } from "@/routes/play/built-by";
import { runRow, summary } from "@/test/fixtures";

beforeEach(() => mockIPC(() => {}));
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearMocks();
});

const row = runRow({ seed: "7" }, { state: "started", seed: summary() });

test("a target holding the run's seed names the version that built it", async () => {
  const built = vi
    .spyOn(commands, "runBuiltBy")
    .mockResolvedValue({ status: "ok", data: "0.33.0" });
  render(<BuiltBy row={row} />);
  expect(await screen.findByText("Built by v0.33.0")).toBeTruthy();
  expect(built).toHaveBeenCalledWith("fake-run");
});

test("an install the stamp can't name says nothing", async () => {
  const built = vi
    .spyOn(commands, "runBuiltBy")
    .mockResolvedValue({ status: "ok", data: null });
  const { container } = render(<BuiltBy row={row} />);
  await waitFor(() => expect(built).toHaveBeenCalled());
  expect(container.textContent).toBe("");
});
