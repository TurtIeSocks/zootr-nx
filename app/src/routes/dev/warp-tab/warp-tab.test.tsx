import {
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

const MARKET = "FakeHill_FrontOfMarket";
const GATE = "FakeKakariko_FrontOfGate";

/** The warp button of the place `spot` in the list labelled `list`. */
const place = (list: string, spot: string) =>
  within(screen.getByRole("list", { name: list })).getByRole("button", {
    name: new RegExp(`^${spot}`),
  });

test("lists the places for Link's age by area", async () => {
  await renderReady();
  expect(buttonsIn("FakeHill").map((b) => b.textContent)).toEqual([MARKET, ""]);
  expect(screen.getByRole("list", { name: "FakeKakariko" })).toBeTruthy();
});

test("a teleport says what happened in the activity line, and a refusal shows as one", async () => {
  await renderReady();
  fireEvent.click(place("FakeHill", MARKET));
  expect(devTeleport).toHaveBeenCalledWith(`FakeHill_Child/${MARKET}`);
  expect((await screen.findByRole("status")).textContent).toBe("sent");

  devTeleport.mockImplementationOnce(() => err("an event is playing"));
  fireEvent.click(place("FakeHill", MARKET));
  expect((await screen.findByRole("alert")).textContent).toBe(
    `Couldn't warp to ${MARKET}: an event is playing`,
  );
});

test("the search narrows the places", async () => {
  await renderReady();
  fireEvent.change(screen.getByRole("textbox", { name: "Search places" }), {
    target: { value: "gate" },
  });
  expect(screen.queryByRole("list", { name: "FakeHill" })).toBeNull();
  expect(screen.getByRole("list", { name: "FakeKakariko" })).toBeTruthy();
});

test("a star toggles, persists, and lists the place under Starred", async () => {
  await renderReady();
  expect(screen.queryByRole("list", { name: "Starred" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: `Star ${GATE}` }));
  expect(useUi.getPath("dev.starred")).toEqual([`FakeKakariko_Child/${GATE}`]);
  const starred = screen.getByRole("list", { name: "Starred" });
  expect(within(starred).getByText("FakeKakariko")).toBeTruthy();
  fireEvent.click(place("Starred", GATE));
  expect(devTeleport).toHaveBeenCalledWith(`FakeKakariko_Child/${GATE}`);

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
  fireEvent.click(place("FakeKakariko", GATE));
  await vi.waitFor(() =>
    expect(useUi.getPath("dev.recent.places")[0]).toBe(
      `FakeKakariko_Child/${GATE}`,
    ),
  );
  expect(useUi.getPath("dev.recent.places")).toHaveLength(6);
  const shown = screen.getByRole("list", { name: "Recent" });
  expect(within(shown).getAllByRole("listitem")).toHaveLength(RECENT_PLACES);
  fireEvent.click(place("FakeHill", MARKET));
  await vi.waitFor(() =>
    expect(useUi.getPath("dev.recent.places").slice(0, 2)).toEqual([
      `FakeHill_Child/${MARKET}`,
      `FakeKakariko_Child/${GATE}`,
    ]),
  );
  fireEvent.click(place("Recent", GATE));
  await vi.waitFor(() =>
    expect(useUi.getPath("dev.recent.places").slice(0, 2)).toEqual([
      `FakeKakariko_Child/${GATE}`,
      `FakeHill_Child/${MARKET}`,
    ]),
  );
  expect(useUi.getPath("dev.recent.places")).toHaveLength(7);

  devTeleport.mockImplementationOnce(() => err("an event is playing"));
  const before = useUi.getPath("dev.recent.places");
  fireEvent.click(place("FakeHill", MARKET));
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
