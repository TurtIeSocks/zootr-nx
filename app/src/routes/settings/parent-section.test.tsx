import { clearMocks } from "@tauri-apps/api/mocks";
import {
  cleanup,
  fireEvent,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { useUi } from "@/stores/ui";
import { saved, show, toggle } from "@/test/settings-view";

afterEach(() => {
  cleanup();
  clearMocks();
  vi.restoreAllMocks();
  useUi.setPath("settings", { closed: [], reset: "defaults", picks: {} });
});

const place = (id: string, name: string) =>
  toggle(id, `No Fake Lens: ${name}`, {
    group: "Pro",
    section: "Fake Lens",
    parent: "no-lens",
    description: `What ${name} asks`,
  });

/** A section headed by the toggle that turns on the rest of it, and one
 * with no parent. */
const defs = [
  toggle("no-lens", "No Fake Lens", { group: "Pro", section: "Fake Lens" }),
  place("no-lens-temple", "Fake Temple"),
  place("no-lens-well", "Fake Well"),
  toggle("hover", "Fake Hover", { group: "Pro", section: "Tricks" }),
];

const open = (settings = {}) => show({ defs, section: "Pro", settings });

const pick = (word: "All" | "None") =>
  screen.getByRole("button", { name: `${word} in Fake Lens` });

const row = (name: string) => screen.getByRole("switch", { name });

test("a place is a switch named without its parent, with its text", () => {
  const onChange = open();
  expect(row("No Fake Lens")).toBeTruthy();
  expect(row("Fake Hover")).toBeTruthy();
  expect(screen.getByText("What Fake Temple asks")).toBeTruthy();
  expect(screen.queryByText("No Fake Lens: Fake Temple")).toBeNull();
  expect(screen.queryByRole("checkbox")).toBeNull();
  fireEvent.click(row("Fake Temple"));
  expect(saved(onChange)).toEqual({ "no-lens-temple": true });
});

test("with the parent on, its places show on and locked, saying why", () => {
  open({ "no-lens": true, "no-lens-well": false });
  for (const name of ["Fake Temple", "Fake Well"]) {
    expect(row(name).getAttribute("aria-checked")).toBe("true");
    expect(row(name).hasAttribute("disabled")).toBe(true);
    const drawn = row(name).closest("[data-reveal]") as HTMLElement;
    expect(within(drawn).getByText(/On because of/).textContent).toContain(
      "No Fake Lens",
    );
  }
  expect(row("No Fake Lens").hasAttribute("disabled")).toBe(false);
});

test("All saves the parent alone, and None after it leaves nothing on", async () => {
  const onChange = open();
  fireEvent.click(pick("All"));
  await waitFor(() => expect(saved(onChange)).toEqual({ "no-lens": true }));
  await waitFor(() =>
    expect(pick("All").getAttribute("aria-disabled")).toBe("true"),
  );
  fireEvent.click(pick("None"));
  await waitFor(() => expect(saved(onChange)).toEqual({ "no-lens": false }));
  await waitFor(() =>
    expect(row("Fake Temple").getAttribute("aria-checked")).toBe("false"),
  );
});

test("None turns off the places saved on under the parent too", async () => {
  const onChange = open({ "no-lens": true, "no-lens-well": true });
  fireEvent.click(pick("None"));
  await waitFor(() =>
    expect(saved(onChange)).toEqual({
      "no-lens": false,
      "no-lens-well": false,
    }),
  );
});
