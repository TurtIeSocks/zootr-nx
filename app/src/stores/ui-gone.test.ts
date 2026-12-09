import { expect, test } from "vitest";
import { createUi, memory } from "@/stores/ui";
import { dropGone } from "@/stores/ui-gone";

test("a saved view loses History's filter, the Get Started card and a folder that is gone", () => {
  expect(
    dropGone({
      theme: "dark",
      getStarted: { dismissed: true },
      play: { tab: "history", history: "starred" },
    }),
  ).toEqual({ theme: "dark", play: { tab: null } });
  expect(dropGone({ play: { tab: "archipelago", history: "all" } })).toEqual({
    play: { tab: null },
  });
  expect(dropGone({ play: { tab: "favorites", history: "all" } })).toEqual({
    play: { tab: "favorites" },
  });
});

test("a saved route to Test Setup opens Settings", () => {
  const route = { tab: "Settings", section: "test", run: null };
  expect(dropGone({ route }).route).toEqual({ ...route, section: "settings" });
  const shuffles = { ...route, section: "Shuffles" };
  expect(dropGone({ route: shuffles }).route).toEqual(shuffles);
});

test("loading an old saved view runs it through", async () => {
  const storage = memory();
  storage.setItem("ui", {
    state: {
      tab: "Settings",
      section: "test",
      play: { tab: "history", history: "all" },
      getStarted: { dismissed: false },
    } as never,
    version: 2,
  });
  const ui = createUi(storage);
  await ui.persist.rehydrate();
  const state = ui.getState();
  expect(state.route).toEqual({
    tab: "Settings",
    section: "settings",
    run: null,
  });
  expect(state.play).toEqual({ tab: null });
  expect(state).not.toHaveProperty("getStarted");
});
