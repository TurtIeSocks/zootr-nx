import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands, type DevLogic, events } from "@/bindings";
import { useDevLogic } from "@/features/map-view/dev-logic";

/** Tells every reader the files on disk changed, as the app does. */
let changed: (() => void)[] = [];

beforeEach(() => {
  changed = [];
  vi.spyOn(commands, "devLogicWatch").mockResolvedValue(undefined);
  vi.spyOn(events.devLogicChanged, "listen").mockImplementation(async (cb) => {
    const tell = () => cb({ event: "", id: 0, payload: null });
    changed.push(tell);
    return () => {
      changed = changed.filter((c) => c !== tell);
    };
  });
});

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

const tell = () =>
  act(async () => {
    for (const c of changed) c();
  });

test("a file saved on disk is read with no focus, and not once off", async () => {
  let version = 0;
  const read = vi
    .spyOn(commands, "devLogic")
    .mockImplementation(async () => ({ status: "ok", data: logic(++version) }));
  const { result, rerender } = renderHook(({ on }) => useDevLogic(on), {
    initialProps: { on: true },
  });
  await waitFor(() => expect(result.current.logic?.version).toBe(1));
  await tell();
  expect(result.current.logic?.version).toBe(2);
  rerender({ on: false });
  await tell();
  expect(read).toHaveBeenCalledTimes(2);
});

test("a read that finds the same logic hands back what it had, and a new error shows and goes", async () => {
  const error = { path: "fake.toml", line: 2, message: "half saved" };
  let now = logic(1);
  vi.spyOn(commands, "devLogic").mockImplementation(async () => ({
    status: "ok",
    data: structuredClone(now),
  }));
  const { result } = renderHook(() => useDevLogic(true));
  await waitFor(() => expect(result.current.logic?.version).toBe(1));
  const had = result.current;
  await tell();
  await tell();
  expect(result.current).toBe(had);
  now = { ...now, error };
  await tell();
  expect(result.current.logic?.error).toEqual(error);
  now = logic(1);
  await tell();
  expect(result.current.logic?.error).toBeNull();
});

test("the app looks at the files for a window while anything in it reads them", async () => {
  vi.spyOn(commands, "devLogic").mockImplementation(async () => ({
    status: "ok",
    data: logic(1),
  }));
  const watch = vi.mocked(commands.devLogicWatch);
  const read = ({ on }: { on: boolean }) => useDevLogic(on);
  const map = renderHook(read, { initialProps: { on: false } });
  expect(watch).not.toHaveBeenCalled();
  map.rerender({ on: true });
  const bench = renderHook(read, { initialProps: { on: true } });
  expect(watch.mock.calls).toEqual([[true]]);
  map.rerender({ on: false });
  expect(watch.mock.calls).toEqual([[true]]);
  bench.unmount();
  expect(watch.mock.calls).toEqual([[true], [false]]);
  await act(async () => {});
});
