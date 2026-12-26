import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { row } from "@/routes/checks/fixture";
import { DrawerWindow } from "@/routes/pop-out/drawer-window/drawer-window";
import { useChecks } from "@/stores/checks";

/** What the drawer was asked and told. */
const app = vi.hoisted(() => ({
  card: { hash: "4" as string | null, side: "start", align: "end", room: 216 },
  asked: [] as (string | null)[],
  shut: 0,
  hear: [] as ((e: { payload: unknown }) => void)[],
}));

/** How many times the drawer drew its card's frame. */
const frame = vi.hoisted(() => ({ draws: 0 }));

vi.mock("@/features/map-view", async (actual) => {
  const real = await actual<typeof import("@/features/map-view")>();
  return {
    ...real,
    FlatCards: (props: Parameters<typeof real.FlatCards>[0]) => {
      frame.draws += 1;
      return <real.FlatCards {...props} />;
    },
  };
});
vi.mock("@/stores/checks", async (actual) => ({
  ...(await actual<typeof import("@/stores/checks")>()),
  init: () => Promise.resolve(),
}));
vi.mock("@/stores/seeds", async (actual) => ({
  ...(await actual<typeof import("@/stores/seeds")>()),
  init: () => Promise.resolve(),
}));
vi.mock("@/bindings", () => ({
  commands: {
    drawerCard: () => Promise.resolve(app.card),
    minimapDrawer: (hash: string | null) => {
      app.asked.push(hash);
      return Promise.resolve({ status: "ok", data: null });
    },
    drawerShut: () => {
      app.shut += 1;
      return Promise.resolve({ status: "ok", data: null });
    },
    checksDetails: () =>
      Promise.resolve({
        status: "ok",
        data: { steps: [], ages: [], room: null },
      }),
  },
  events: {
    drawerCard: {
      listen: (cb: (typeof app.hear)[number]) => {
        app.hear.push(cb);
        return Promise.resolve(() => {});
      },
    },
  },
}));

afterEach(() => {
  cleanup();
  app.asked = [];
  app.shut = 0;
  app.hear = [];
});

test("the drawer slides its check's card out, and hides once it's slid back", async () => {
  useChecks.setState({ rows: [row("4", "Fake Keep", "Deep")], stones: [] });
  const { container } = render(<DrawerWindow />);
  const card = await screen.findByRole("region", { name: "Check detail" });
  expect(screen.getByText("Deep")).toBeTruthy();
  const drawer = container.querySelector("[data-open]") as HTMLElement;
  expect(drawer.getAttribute("data-open")).toBe("true");
  // As tall as the card, up to the minimap's height less its margin.
  expect(drawer.style.getPropertyValue("--room")).toBe("200px");
  // Its close asks the minimap's drawer to shut.
  fireEvent.click(
    (card.querySelector("button[aria-label='Close']") as HTMLElement) ??
      screen.getByRole("button", { name: /close/i }),
  );
  expect(app.asked).toEqual([null]);
  for (const hear of app.hear) hear({ payload: { ...app.card, hash: null } });
  // The card stays drawn while it slides, then the window hides.
  await screen.findByText("Deep");
  await vi.waitFor(() => expect(app.shut).toBe(1));
  expect(drawer.getAttribute("data-open")).toBe("false");
});

test("a change of the rows draws the card, not the drawer's frame", async () => {
  useChecks.setState({ rows: [row("4", "Fake Keep", "Deep")], stones: [] });
  render(<DrawerWindow />);
  await screen.findByText("Deep");
  const before = frame.draws;
  act(() => {
    useChecks.setState({ rows: [row("4", "Fake Keep", "Shallow")] });
  });
  await screen.findByText("Shallow");
  expect(frame.draws).toBe(before);
});
