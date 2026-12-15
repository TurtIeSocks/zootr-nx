import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { PlandoOptions } from "@/bindings";
import { pin, state } from "@/features/map-view/fixture";
import { full } from "@/lib/config";
import { RequestProvider } from "@/lib/request-provider";
import { row } from "@/routes/checks/fixture";
import { useConfig } from "@/stores/config";

/** How often the map's frame drew: it draws the item drawer beside the
 * map, and the mock calls the real drawer inside its own. */
const frame = vi.hoisted(() => ({ draws: 0 }));
vi.mock("@/routes/settings/plando-drawer", async (original) => {
  const real =
    await original<typeof import("@/routes/settings/plando-drawer")>();
  return {
    ...real,
    PlandoDrawer: (props: Parameters<typeof real.PlandoDrawer>[0]) => {
      frame.draws++;
      return real.PlandoDrawer(props);
    },
  };
});
vi.mock("@/bindings", () => ({
  commands: {
    mapState: () =>
      Promise.resolve({
        status: "ok",
        data: state({ id: null, pins: [] }),
      }),
    plandoPins: () =>
      Promise.resolve({
        status: "ok",
        data: {
          spots: ["1", "2"].map((h) => row(h, "Fake Field", "Chest").spot),
          pins: [
            pin("1", "FakeField_Child", 10, 10),
            pin("2", "FakeField_Child", 50, 50),
          ],
        },
      }),
    setConfig: () => Promise.resolve({ status: "ok", data: [] }),
  },
  events: {},
}));

import { PlandoMap } from "@/routes/settings/plando-map";

afterEach(cleanup);

const check = (hash: string, place: string) => ({
  hash,
  area: "Fake Field",
  place,
  name: null,
  vanilla: "Green Rupee",
  needs: null,
});

const OPTIONS: PlandoOptions = {
  checks: [check("1", "Near"), check("2", "Far")],
  items: [],
  outside: [],
  error: null,
};

const wait = (ms: number) =>
  act(() => new Promise<void>((r) => setTimeout(r, ms)));

/** Runs `change`, lets the map settle, and says how often the frame drew. */
async function counted(change: () => unknown) {
  const before = frame.draws;
  await act(async () => {
    await change();
  });
  await wait(400);
  return frame.draws - before;
}

/** The map open on the Fake Field, with its pins and no card. */
async function open() {
  const config = full({ place: {} });
  useConfig.setPath("config", config);
  render(
    <RequestProvider>
      <PlandoMap plando={config.place} options={OPTIONS} />
    </RequestProvider>,
  );
  await screen.findByRole("img", { name: "World map" });
  fireEvent.click(screen.getByRole("button", { name: /^Fake Field:/ }));
  await screen.findByRole("img", { name: "Map of Fake Field" });
  // The counter sees a draw at all.
  expect(frame.draws).toBeGreaterThan(0);
}

const pinOf = (name: string) =>
  screen.getByRole("button", { name: new RegExp(`^${name},`) });

test("hovering a pin draws the plando map's frame no more, though its card comes", async () => {
  await open();
  const hovered = await counted(() => fireEvent.pointerEnter(pinOf("Near")));
  expect(
    await screen.findByRole("dialog", { name: "Plando check preview" }),
  ).toBeTruthy();
  expect(hovered).toBe(0);
});

test("picking a pin draws the plando map's frame no more, though its card comes", async () => {
  await open();
  const picked = await counted(() => fireEvent.click(pinOf("Far")));
  expect(
    await screen.findByRole("dialog", { name: "Plando check" }),
  ).toBeTruthy();
  expect(picked).toBe(0);
});
