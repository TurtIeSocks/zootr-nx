import { act, cleanup, render } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { Event, Numbered, Session } from "@/bindings";
import { LiveView } from "@/routes/live/live-view";
import { init } from "@/stores/live";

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

/** How often the Types menu drew. */
const drawn = vi.hoisted(() => ({ menu: 0 }));
vi.mock("@/components/log-view/hidden-menu", () => ({
  HiddenMenu: () => {
    drawn.menu++;
    return null;
  },
}));

afterEach(cleanup);

const row = (hash: number, kind: string) =>
  send({
    type: "Row",
    at: 75,
    save: false,
    change: { hash, name: `Value${hash}`, label: null, kind, change: "1 -> 2" },
  });

test("a row of a kind already listed does not draw the Types menu again", async () => {
  await act(init);
  render(<LiveView />);
  send({ type: "Started", session });
  send({ type: "Status", status: { state: "Recording", session } });
  row(1, "Int");
  const before = drawn.menu;
  for (let hash = 2; hash < 12; hash++) row(hash, "Int");
  expect(drawn.menu - before).toBe(0);
  row(99, "Bool");
  expect(drawn.menu - before).toBeGreaterThan(0);
});
