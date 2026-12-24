import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { Dev } from "@/routes/dev/dev";
import { useDev } from "@/stores/dev";
import { useUi } from "@/stores/ui";
import {
  devAge,
  devLink,
  devSlay,
  devSwitches,
  devTeleport,
  devTime,
  devWarpTo,
  err,
  game,
  ok,
  slaying,
} from "@/test/dev-game";
import { fakeGame, renderReady } from "@/test/dev-window";
import { shownItem, shownItems } from "@/test/native-menu";

vi.mock("@/bindings", async () => (await import("@/test/dev-game")).bindings);
vi.mock("@tauri-apps/api/menu", () => import("@/test/native-menu"));
vi.mock(
  "@tauri-apps/api/window",
  async () => (await import("@/test/dev-game")).fakeWindow,
);

fakeGame();

/** The header's two lines: where Link is. */
const where = () => screen.getByRole("banner");

test("the place line names the area once, the map id left to its tip", async () => {
  await renderReady();
  expect(within(where()).getAllByText("Fake Hill")).toHaveLength(1);
  expect(within(where()).queryByText("FakeHill_Child")).toBeNull();
});

test("the place line shows the last warp's spot until the map changes", async () => {
  await renderReady();
  fireEvent.click(
    within(screen.getByRole("list", { name: "Fake Hill" })).getByRole(
      "button",
      {
        name: "Market Side",
      },
    ),
  );
  await vi.waitFor(() => expect(devTeleport).toHaveBeenCalled());
  expect(
    await within(where()).findByText("Fake Hill · Market Side"),
  ).toBeTruthy();

  act(() => useDev.setPath("game.state.map", "FakeKakariko_Child"));
  expect(within(where()).queryByText("Fake Hill · Market Side")).toBeNull();
  expect(within(where()).getAllByText("Fake Kakariko")).toHaveLength(1);
});

test("a loading map and a playing event show as a badge", async () => {
  await renderReady();
  act(() => useDev.setPath("game.state.loading", true));
  expect(within(where()).getByText("Loading")).toBeTruthy();
  act(() => {
    useDev.setPath("game.state.loading", false);
    useDev.setPath("game.state.event", true);
  });
  expect(within(where()).getByText("Event Playing")).toBeTruthy();
});

test("the age picker shows Link's age and sends dev_age only for the other", async () => {
  await renderReady();
  const age = screen.getByRole("group", { name: "Age" });
  const child = within(age).getByRole("button", { name: "Child" });
  expect(child.getAttribute("aria-pressed")).toBe("true");
  fireEvent.click(child);
  expect(devAge).not.toHaveBeenCalled();
  fireEvent.click(within(age).getByRole("button", { name: "Adult" }));
  expect(devAge).toHaveBeenCalledTimes(1);
  expect((await screen.findByRole("status")).textContent).toBe(
    "now adult, to FakeHill_Adult/X",
  );
});

test("the clock chip shows what the game reads, and an hour sets it", async () => {
  await renderReady();
  fireEvent.click(screen.getByRole("button", { name: "14:32" }));
  fireEvent.click(await screen.findByRole("button", { name: "18:00" }));
  expect(devTime).toHaveBeenCalledWith(18);
  expect((await screen.findByRole("status")).textContent).toBe("set");
});

test("no clock read, no chip", async () => {
  await renderReady();
  act(() => useDev.setPath("clock", null));
  expect(screen.queryByRole("button", { name: "14:32" })).toBeNull();
});

test("the switch chips show what the game holds, and a toggle sets one", async () => {
  await renderReady();
  const health = screen.getByRole("button", { name: "Health" });
  const magic = screen.getByRole("button", { name: "Magic" });
  expect(health.getAttribute("aria-pressed")).toBe("true");
  expect(magic.getAttribute("aria-pressed")).toBe("false");
  expect(
    screen
      .getByRole("button", { name: "Resources" })
      .getAttribute("aria-pressed"),
  ).toBe("false");

  fireEvent.click(magic);
  expect(devSwitches).toHaveBeenCalledWith({
    health: true,
    magic: true,
    resources: false,
  });
  expect((await screen.findByRole("status")).textContent).toBe(
    "Infinite magic on",
  );
  expect(magic.getAttribute("aria-pressed")).toBe("true");
});

test("the slay button follows the fight, and off says how many died", async () => {
  await renderReady();
  const slay = screen.getByRole("button", { name: "Slay enemies" });
  expect(slay.getAttribute("aria-pressed")).toBe("false");

  fireEvent.click(slay);
  expect(devSlay).toHaveBeenLastCalledWith(true);
  expect((await screen.findByRole("status")).textContent).toBe(
    "Slay enemies on",
  );
  expect(slay.getAttribute("aria-pressed")).toBe("true");

  slaying.killed = 2;
  fireEvent.click(slay);
  await waitFor(() =>
    expect(screen.getByRole("status").textContent).toBe(
      "Slay enemies off, 2 killed",
    ),
  );
  expect(devSlay).toHaveBeenLastCalledWith(false);
  expect(slay.getAttribute("aria-pressed")).toBe("false");
});

test("a fight that ends by itself turns the slay button off", async () => {
  vi.useFakeTimers();
  try {
    slaying.on = true;
    render(<Dev />);
    await act(() => vi.advanceTimersByTimeAsync(0));
    const slay = screen.getByRole("button", { name: "Slay enemies" });
    expect(slay.getAttribute("aria-pressed")).toBe("true");
    slaying.on = false;
    await act(() => vi.advanceTimersByTimeAsync(1000));
    expect(slay.getAttribute("aria-pressed")).toBe("false");
  } finally {
    vi.useRealTimers();
  }
});

test("the mode button floats the window over the game", async () => {
  await renderReady();
  fireEvent.click(screen.getByRole("button", { name: "Window mode" }));
  await waitFor(() => expect(shownItems.length).toBeGreaterThan(0));
  act(() => shownItem("Floating").action?.());
  expect(useUi.getState().pop.mode).toBe("floating");
  // The bar has the same button, so the header's goes.
  expect(screen.queryByRole("button", { name: "Window mode" })).toBeNull();
  act(() => useUi.setPath("pop.mode", "window"));
});

test("a poll that finds the game unchanged keeps what it held", async () => {
  vi.useFakeTimers();
  try {
    render(<Dev />);
    await act(() => vi.advanceTimersByTimeAsync(0));
    const held = useDev.getState().game;
    expect(held.state?.map).toBe("FakeHill_Child");
    await act(() => vi.advanceTimersByTimeAsync(1000));
    expect(useDev.getState().game).toBe(held);
  } finally {
    vi.useRealTimers();
  }
});

test("with the game gone, the line says so", async () => {
  game.state = undefined;
  render(<Dev />);
  expect(await within(where()).findByText("Game not running")).toBeTruthy();
});

test("Link's place shows beside the clock, and a point typed there warps him", async () => {
  await renderReady();
  const spot = await within(where()).findByRole("button", {
    name: "0.0 0.0 0.0",
  });
  fireEvent.click(spot);
  const z = (await screen.findByRole("spinbutton", {
    name: "Warp to z",
  })) as HTMLInputElement;
  expect(z.value).toBe("0.0");
  fireEvent.change(z, { target: { value: "" } });
  const warp = screen.getByRole("button", { name: "Warp" });
  expect(warp.hasAttribute("disabled")).toBe(true);
  fireEvent.change(z, { target: { value: "12.5" } });
  fireEvent.click(warp);
  await waitFor(() => expect(devWarpTo).toHaveBeenCalledWith([0, 0, 12.5]));
  expect((await screen.findByRole("status")).textContent).toBe("warped");
});

// Last: a failed read's wait outlives the test, in the store's module.
test("Link's place isn't read while a request runs, nor for a while after the hook doesn't take a read", async () => {
  vi.useFakeTimers();
  try {
    render(<Dev />);
    await act(() => vi.advanceTimersByTimeAsync(0));
    expect(devLink).toHaveBeenCalledTimes(1);
    act(() => useDev.setPath("activity.running", { kind: "warp", what: "x" }));
    await act(() => vi.advanceTimersByTimeAsync(3000));
    expect(devLink).toHaveBeenCalledTimes(1);
    act(() => useDev.setPath("activity.running", null));
    devLink.mockImplementation(() => err("the hook didn't pick it up"));
    await act(() => vi.advanceTimersByTimeAsync(1000));
    expect(devLink).toHaveBeenCalledTimes(2);
    await act(() => vi.advanceTimersByTimeAsync(3000));
    expect(devLink).toHaveBeenCalledTimes(2);
    await act(() => vi.advanceTimersByTimeAsync(3000));
    expect(devLink).toHaveBeenCalledTimes(3);
  } finally {
    devLink.mockImplementation(() => ok([0, 0, 0]));
    vi.useRealTimers();
  }
});
