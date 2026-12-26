import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { poll } from "@/lib/poll";

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

test("asks at once, then every turn until stopped", async () => {
  const ask = vi.fn(async () => {});
  const stop = poll(ask, 100);
  expect(ask).toHaveBeenCalledTimes(1);
  await vi.advanceTimersByTimeAsync(200);
  expect(ask).toHaveBeenCalledTimes(3);
  stop();
  await vi.advanceTimersByTimeAsync(500);
  expect(ask).toHaveBeenCalledTimes(3);
});

test("skips its turns while an answer is out", async () => {
  let answer = () => {};
  const ask = vi.fn(
    () =>
      new Promise<void>((done) => {
        answer = done;
      }),
  );
  const stop = poll(ask, 100);
  await vi.advanceTimersByTimeAsync(1000);
  expect(ask).toHaveBeenCalledTimes(1);
  answer();
  await vi.advanceTimersByTimeAsync(100);
  expect(ask).toHaveBeenCalledTimes(2);
  stop();
});

test("later leaves out the first", async () => {
  const ask = vi.fn(async () => {});
  const stop = poll(ask, 100, { later: true });
  expect(ask).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(100);
  expect(ask).toHaveBeenCalledTimes(1);
  stop();
});
