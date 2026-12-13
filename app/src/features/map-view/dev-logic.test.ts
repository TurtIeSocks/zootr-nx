import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { commands, type DevLogic } from "@/bindings";
import { useDevLogic } from "@/features/map-view/dev-logic";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const logic = (version: number): DevLogic => ({
  disk: true,
  error: null,
  rules: { "1": "yours" },
  version,
});

test("dev mode reads the logic again on focus and on ⌘R, and not while off", async () => {
  let version = 0;
  const read = vi
    .spyOn(commands, "devLogic")
    .mockImplementation(async () => ({ status: "ok", data: logic(++version) }));
  const { result, rerender } = renderHook(({ on }) => useDevLogic(on), {
    initialProps: { on: false },
  });
  expect(read).not.toHaveBeenCalled();
  expect(result.current.logic).toBeNull();
  rerender({ on: true });
  await waitFor(() => expect(result.current.logic?.version).toBe(1));
  act(() => {
    window.dispatchEvent(new Event("focus"));
  });
  await waitFor(() => expect(result.current.logic?.version).toBe(2));
  const key = new KeyboardEvent("keydown", {
    key: "r",
    metaKey: true,
    cancelable: true,
  });
  act(() => {
    window.dispatchEvent(key);
  });
  await waitFor(() => expect(result.current.logic?.version).toBe(3));
  expect(key.defaultPrevented).toBe(true);
  rerender({ on: false });
  act(() => {
    window.dispatchEvent(new Event("focus"));
  });
  expect(read).toHaveBeenCalledTimes(3);
  expect(result.current.logic).toBeNull();
});

test("a read that fails says why and keeps what it had", async () => {
  const read = vi
    .spyOn(commands, "devLogic")
    .mockResolvedValueOnce({ status: "ok", data: logic(1) })
    .mockResolvedValueOnce({
      status: "error",
      error: "Set the game dump first",
    });
  const { result } = renderHook(() => useDevLogic(true));
  await waitFor(() => expect(result.current.logic?.version).toBe(1));
  act(() => result.current.reload());
  await waitFor(() =>
    expect(result.current.failed).toBe("Set the game dump first"),
  );
  expect(result.current.logic?.version).toBe(1);
  expect(read).toHaveBeenCalledTimes(2);
});
