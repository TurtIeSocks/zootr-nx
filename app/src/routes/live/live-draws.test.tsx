import { act, cleanup, render } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { Event, Numbered, Session } from "@/bindings";
import { Live } from "@/routes/live/live";
import { init, useLive } from "@/stores/live";

const session: Session = {
  source: "Live",
  reason: null,
  log: "/l.log",
  unsaved: null,
  started: "22:51",
};

const backend = vi.hoisted(() => ({
  listener: undefined as ((e: { payload: Numbered }) => void) | undefined,
  next: 0,
}));
const send = (event: Event) =>
  act(() => backend.listener?.({ payload: { seq: backend.next++, event } }));

vi.mock("@/bindings", () => ({
  events: {
    liveEvent: {
      listen: (cb: (e: { payload: Numbered }) => void) => {
        backend.listener = cb;
        return Promise.resolve(() => {});
      },
    },
  },
  commands: {
    liveState: () =>
      Promise.resolve({
        status: { state: "Waiting", reason: null },
        events: [],
        dropped: 0,
        next: 0,
      }),
  },
}));

/** How often the log's frame and its rows drew. */
const drawn = vi.hoisted(() => ({ tail: 0, row: 0 }));
vi.mock("@/components/log-view/use-selection", async (original) => {
  const real =
    await original<typeof import("@/components/log-view/use-selection")>();
  return {
    ...real,
    useLine: (id: number) => {
      drawn.row++;
      return real.useLine(id);
    },
  };
});

vi.mock("@/components/log-view/tail", async (original) => {
  const real = await original<typeof import("@/components/log-view/tail")>();
  return {
    Tail: (props: Parameters<typeof real.Tail>[0]) => {
      drawn.tail++;
      return real.Tail(props);
    },
  };
});

afterEach(cleanup);

test("a new session log does not draw the log's frame again", async () => {
  await act(init);
  render(<Live />);
  send({ type: "Started", session });
  send({ type: "Status", status: { state: "Recording", session } });
  const before = drawn.tail;
  act(() => useLive.setPath("session.log", "/m.log"));
  expect(drawn.tail - before).toBe(0);
});

test("a resize does not draw the log's frame again", async () => {
  let measure: (() => void) | undefined;
  let width = 0;
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(cb: () => void) {
        measure = cb;
      }
      observe() {}
      disconnect() {}
    },
  );
  const size = vi
    .spyOn(HTMLElement.prototype, "clientWidth", "get")
    .mockImplementation(() => width);
  await act(init);
  render(<Live />);
  const before = drawn.tail;
  width = 640;
  act(() => measure?.());
  size.mockRestore();
  vi.unstubAllGlobals();
  expect(drawn.tail - before).toBe(0);
});

test("a second session's log draws no row", async () => {
  backend.next = 0;
  await act(init);
  render(<Live />);
  send({ type: "Started", session });
  send({ type: "Status", status: { state: "Recording", session } });
  for (const hash of [1, 2, 3])
    send({
      type: "Row",
      at: 75,
      save: false,
      change: {
        hash,
        name: `Fake.Value${hash}`,
        label: null,
        kind: "Int",
        change: "1 -> 2",
      },
    });
  expect(drawn.row).toBeGreaterThan(0);
  act(() => useLive.setPath("session.log", "/m.log"));
  const before = drawn.row;
  act(() => useLive.setPath("session.log", "/n.log"));
  expect(drawn.row - before).toBe(0);
});
