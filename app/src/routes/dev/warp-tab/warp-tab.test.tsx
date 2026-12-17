import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { Dev } from "@/routes/dev/dev";
import { RECENT_PLACES } from "@/routes/dev/requests";
import { useUi } from "@/stores/ui";
import { devTeleport, err } from "@/test/dev-game";
import { buttonsIn, fakeGame, renderReady } from "@/test/dev-window";

vi.mock("@/bindings", async () => (await import("@/test/dev-game")).bindings);
vi.mock(
  "@tauri-apps/api/window",
  async () => (await import("@/test/dev-game")).fakeWindow,
);

fakeGame();

const MARKET = "Market Side";
const GATE = "Gate Side";
/** The same two, as the game and the stores name them. */
const MARKET_PLACE = "FakeHill_Child/FakeHill_FrontOfMarket";
const GATE_PLACE = "FakeKakariko_Child/FakeKakariko_FrontOfGate";

/** The warp button of the place `spot` in the list labelled `list`. */
const place = (list: string, spot: string) =>
  within(screen.getByRole("list", { name: list })).getByRole("button", {
    name: new RegExp(`^${spot}`),
  });

test("lists the places for Link's age by area", async () => {
  await renderReady();
  expect(buttonsIn("Fake Hill").map((b) => b.textContent)).toEqual([
    MARKET,
    "",
  ]);
  expect(screen.getByRole("list", { name: "Fake Kakariko" })).toBeTruthy();
});

test("Link's area comes first, then the dungeons in one group, then the rest", async () => {
  await renderReady();
  expect(
    screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent),
  ).toEqual(["Fake Hill1", "Dungeons1", "Fake Kakariko1"]);
  expect(place("Dungeons", "Fake Temple")).toBeTruthy();
});

test("the search finds a place by the game's own name too", async () => {
  await renderReady();
  fireEvent.change(screen.getByRole("textbox", { name: "Search places" }), {
    target: { value: "FakeHill_FrontOf" },
  });
  expect(buttonsIn("Fake Hill")).toBeTruthy();
  expect(screen.queryByRole("list", { name: "Fake Kakariko" })).toBeNull();
});

test("a place's tip is the game's own name for it", async () => {
  await renderReady();
  act(() => place("Fake Hill", MARKET).focus());
  expect((await screen.findByRole("tooltip")).textContent).toContain(
    MARKET_PLACE,
  );
});

test("a teleport says what happened in the activity line, and a refusal shows as one", async () => {
  await renderReady();
  fireEvent.click(place("Fake Hill", MARKET));
  expect(devTeleport).toHaveBeenCalledWith(MARKET_PLACE);
  expect((await screen.findByRole("status")).textContent).toBe("sent");

  devTeleport.mockImplementationOnce(() => err("an event is playing"));
  fireEvent.click(place("Fake Hill", MARKET));
  expect((await screen.findByRole("alert")).textContent).toBe(
    `Couldn't warp to Fake Hill · ${MARKET}: an event is playing`,
  );
});

test("the search narrows the places", async () => {
  await renderReady();
  fireEvent.change(screen.getByRole("textbox", { name: "Search places" }), {
    target: { value: "gate" },
  });
  expect(screen.queryByRole("list", { name: "Fake Hill" })).toBeNull();
  expect(screen.getByRole("list", { name: "Fake Kakariko" })).toBeTruthy();
});

test("a star toggles, persists, and lists the place under Starred", async () => {
  await renderReady();
  expect(screen.queryByRole("list", { name: "Starred" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: `Star ${GATE}` }));
  expect(useUi.getPath("dev.starred")).toEqual([GATE_PLACE]);
  const starred = screen.getByRole("list", { name: "Starred" });
  expect(within(starred).getByText("Fake Kakariko")).toBeTruthy();
  fireEvent.click(place("Starred", GATE));
  expect(devTeleport).toHaveBeenCalledWith(GATE_PLACE);

  cleanup();
  await renderReady();
  const unstar = screen.getAllByRole("button", { name: `Unstar ${GATE}` });
  expect(unstar[0]?.getAttribute("aria-pressed")).toBe("true");
  fireEvent.click(unstar[0] as HTMLElement);
  expect(useUi.getPath("dev.starred")).toEqual([]);
  expect(screen.queryByRole("list", { name: "Starred" })).toBeNull();
});

test("a warp that works heads Recent, with no repeats, keeping more than it shows", async () => {
  useUi.setPath(
    "dev.recent.places",
    ["1", "2", "3", "4", "5"].map((n) => `FakeHill_Child/Fake_${n}`),
  );
  await renderReady();
  fireEvent.click(place("Fake Kakariko", GATE));
  await vi.waitFor(() =>
    expect(useUi.getPath("dev.recent.places")[0]).toBe(GATE_PLACE),
  );
  expect(useUi.getPath("dev.recent.places")).toHaveLength(6);
  const shown = screen.getByRole("list", { name: "Recent" });
  expect(within(shown).getAllByRole("listitem")).toHaveLength(RECENT_PLACES);
  fireEvent.click(place("Fake Hill", MARKET));
  await vi.waitFor(() =>
    expect(useUi.getPath("dev.recent.places").slice(0, 2)).toEqual([
      MARKET_PLACE,
      GATE_PLACE,
    ]),
  );
  fireEvent.click(place("Recent", GATE));
  await vi.waitFor(() =>
    expect(useUi.getPath("dev.recent.places").slice(0, 2)).toEqual([
      GATE_PLACE,
      MARKET_PLACE,
    ]),
  );
  expect(useUi.getPath("dev.recent.places")).toHaveLength(7);

  devTeleport.mockImplementationOnce(() => err("an event is playing"));
  const before = useUi.getPath("dev.recent.places");
  fireEvent.click(place("Fake Hill", MARKET));
  await screen.findByRole("alert");
  expect(useUi.getPath("dev.recent.places")).toEqual(before);
});

test("the picked tab and search are kept in the view", async () => {
  await renderReady();
  fireEvent.change(screen.getByRole("textbox", { name: "Search places" }), {
    target: { value: "gate" },
  });
  fireEvent.click(screen.getByRole("tab", { name: "Tests" }));
  cleanup();
  render(<Dev />);
  const tests = await screen.findByRole("tab", { name: "Tests" });
  expect(tests.getAttribute("aria-selected")).toBe("true");
  fireEvent.click(screen.getByRole("tab", { name: "Warp" }));
  expect(
    (screen.getByRole("textbox", { name: "Search places" }) as HTMLInputElement)
      .value,
  ).toBe("gate");
});

test("a starred place leaves Recent, which still shows five, and comes back once unstarred", async () => {
  const recent = ["1", "2", "3", "4", "5", "6"].map(
    (n) => `FakeHill_Child/Fake_${n}`,
  );
  useUi.setPath("dev.recent.places", recent);
  useUi.setPath("dev.starred", ["FakeHill_Child/Fake_1"]);
  await renderReady();
  const shown = () =>
    within(screen.getByRole("list", { name: "Recent" }))
      .getAllByRole("listitem")
      .map((li) => li.textContent);
  expect(shown()).toHaveLength(RECENT_PLACES);
  expect(shown()[0]).toMatch(/^Fake_2/);
  fireEvent.click(
    screen.getAllByRole("button", { name: "Unstar Fake_1" })[0] as HTMLElement,
  );
  expect(shown()[0]).toMatch(/^Fake_1/);
  expect(useUi.getPath("dev.recent.places")).toEqual(recent);
});
