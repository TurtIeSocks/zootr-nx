import { fireEvent, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { fakeGame, openTab, renderReady } from "@/test/dev-window";

vi.mock("@/bindings", async () => (await import("@/test/dev-game")).bindings);
vi.mock(
  "@tauri-apps/api/window",
  async () => (await import("@/test/dev-game")).fakeWindow,
);

/** How often the name field drew: it draws with the tab's card, which
 * typing a value must leave alone. */
const drawn = vi.hoisted(() => ({ names: 0, recents: 0 }));
/** How often the recent values drew: they draw with the tab, which typing
 * a name must leave alone. */
vi.mock("@/routes/dev/values-tab/recent-values", async (original) => {
  const real =
    await original<typeof import("@/routes/dev/values-tab/recent-values")>();
  return {
    ...real,
    RecentValues: () => {
      drawn.recents++;
      return real.RecentValues();
    },
  };
});
vi.mock("@/components/name-field", async (original) => {
  const real = await original<typeof import("@/components/name-field")>();
  return {
    ...real,
    NameField: (props: React.ComponentProps<typeof real.NameField>) => {
      drawn.names++;
      return real.NameField(props);
    },
  };
});

fakeGame();

test("typing in the value field does not draw the tab again", async () => {
  await renderReady();
  await openTab("Values");
  const name = await screen.findByRole("textbox", { name: "GameData Name" });
  fireEvent.change(name, { target: { value: "PlayerStatus.CurrentRupee" } });
  const value = (await screen.findByLabelText("Value")) as HTMLInputElement;
  await vi.waitFor(() => expect(value.value).toBe("42"));
  const before = drawn.names;
  for (const text of ["1", "12", "123"]) {
    fireEvent.change(value, { target: { value: text } });
  }
  expect(value.value).toBe("123");
  expect(drawn.names - before).toBe(0);
});

test("typing a name does not draw the tab again", async () => {
  await renderReady();
  await openTab("Values");
  const name = await screen.findByRole("textbox", { name: "GameData Name" });
  const before = drawn.recents;
  // The counter sees a draw at all.
  expect(before).toBeGreaterThan(0);
  for (const text of ["P", "Pl", "Pla"]) {
    fireEvent.change(name, { target: { value: text } });
  }
  expect(drawn.recents - before).toBe(0);
});
