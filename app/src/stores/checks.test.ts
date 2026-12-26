import { afterEach, expect, test, vi } from "vitest";
import type { ChecksEvent, ChecksState, StandingEvent } from "@/bindings";
import { emptyState, row } from "@/routes/checks/fixture";
import { init, rowAt, stop, useChecks } from "@/stores/checks";

type Hear<T> = (e: { payload: T }) => void;

const backend = vi.hoisted(() => ({
  state: undefined as unknown,
  tick: undefined as Hear<ChecksEvent> | undefined,
  stand: undefined as Hear<StandingEvent> | undefined,
}));

vi.mock("@/bindings", () => {
  const listen = () => Promise.resolve(() => {});
  return {
    commands: {
      checksState: () =>
        Promise.resolve({ status: "ok", data: backend.state as ChecksState }),
    },
    events: {
      checksEvent: {
        listen: async (cb: Hear<ChecksEvent>) => {
          backend.tick = cb;
          return () => {};
        },
      },
      standingEvent: {
        listen: async (cb: Hear<StandingEvent>) => {
          backend.stand = cb;
          return () => {};
        },
      },
      knownEvent: { listen },
      markEvent: { listen },
      roomHintsEvent: { listen },
      stoneReadEvent: { listen },
      doorsEvent: { listen },
    },
  };
});

afterEach(() => stop());

test("one the seed leaves unshuffled ticks and stands, and no total counts it", async () => {
  const web = row("2", "Fake Field", "Web", { unshuffled: true });
  backend.state = emptyState({
    rows: [row("1", "Fake Field", "Near")],
    unshuffled: [web],
  });
  await init();
  const at = () => rowAt(useChecks.getState(), "2");
  const unreached: StandingEvent["unreached"] = [[], []];
  const statuses: StandingEvent["statuses"] = [
    { hash: "2", status: "in_logic" },
  ];
  backend.stand?.({ payload: { seed: 7, statuses, unreached } });
  expect(at()?.status).toBe("in_logic");
  backend.tick?.({
    payload: { seed: 7, hash: "2", checked: true, by: null, ticked: null },
  });
  expect(at()?.checked).toBe(true);
  expect(useChecks.getState()).toMatchObject({ done: 0, total: 1 });
});
