import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import type { Level } from "@/bindings";
import { useLogsDot } from "@/lib/logs/attention";
import { add } from "@/lib/logs/lines";
import { useAppLog } from "@/stores/app-log";

/** How often the sidebar's dot drew. */
const drawn = { renders: 0 };

/** The dot as the sidebar reads it, counting its draws. */
const dot = () =>
  renderHook(() => {
    drawn.renders++;
    return useLogsDot();
  });

afterEach(() => {
  cleanup();
  useAppLog.setState({ lines: [], next: 0, file: null, unsaved: null });
  drawn.renders = 0;
});

const line = (seq: number, level: Level) => ({
  seq,
  level,
  time: "12:00:00",
  text: `line ${seq}`,
  run: null,
});

const push = (seq: number, level: Level) =>
  act(() => useAppLog.setState((s) => add(s, [line(seq, level)])));

test("the dot draws when an error arrives, not for every line", () => {
  const { result } = dot();
  const before = drawn.renders;
  for (let seq = 0; seq < 10; seq++) push(seq, "info");
  expect(drawn.renders - before).toBe(0);
  expect(result.current).toBe(false);
  push(10, "error");
  expect(result.current).toBe(true);
  expect(drawn.renders - before).toBe(1);
});
