import { act, fireEvent, render, screen } from "@testing-library/react";
import { createElement, type ElementType, Profiler } from "react";
import { expect, test, vi } from "vitest";
import { Dev } from "@/dev/dev";
import { fakeGame, openTab, renderReady } from "@/test/dev-window";

/** How often each icon drew, by its name: a component's icon stands for
 * the component. */
const draws = vi.hoisted(() => ({}) as Record<string, number>);
vi.mock("lucide-react", async (original) => {
  const real = await original<typeof import("lucide-react")>();
  const counted = Object.entries(real).map(([name, icon]) => [
    name,
    /^[A-Z]/.test(name) && typeof icon === "object"
      ? (props: object) => {
          draws[name] = (draws[name] ?? 0) + 1;
          return createElement(icon as unknown as ElementType, props);
        }
      : icon,
  ]);
  return Object.fromEntries(counted);
});
vi.mock("@/bindings", async () => (await import("@/test/dev-game")).bindings);
vi.mock(
  "@tauri-apps/api/window",
  async () => (await import("@/test/dev-game")).fakeWindow,
);

fakeGame();

/** Runs `change`, then names the icons that drew during it. */
async function drawn(change: () => unknown) {
  for (const name of Object.keys(draws)) delete draws[name];
  await act(async () => {
    await change();
  });
  return Object.keys(draws).sort();
}

test("a poll that changes nothing draws nothing", async () => {
  vi.useFakeTimers();
  try {
    let commits = 0;
    render(
      <Profiler id="dev" onRender={() => commits++}>
        <Dev />
      </Profiler>,
    );
    await act(() => vi.advanceTimersByTimeAsync(1000));
    // The counter sees a draw at all.
    expect(commits).toBeGreaterThan(0);
    const before = commits;
    await act(() => vi.advanceTimersByTimeAsync(5000));
    expect(commits - before).toBe(0);
  } finally {
    vi.useRealTimers();
  }
});

test("typing in the places search draws its input and its list only", async () => {
  await renderReady();
  const search = screen.getByRole("textbox", { name: "Search places" });
  const icons = await drawn(() =>
    fireEvent.change(search, { target: { value: "market" } }),
  );
  // The input's clear button, and the rows' marks. No tab, no header.
  expect(icons).toEqual(["CornerDownRight", "Star", "X"]);
});

test("switching tabs draws the two tabs that changed, not all five", async () => {
  await renderReady();
  const icons = await drawn(() => openTab("Give"));
  // The tab left and the tab opened, by their icons.
  expect(icons).toContain("MapPin");
  expect(icons).toContain("Gift");
  // Actors, Values and Tests kept still.
  expect(icons).not.toContain("Box");
  expect(icons).not.toContain("Variable");
  expect(icons).not.toContain("FlaskConical");
});
