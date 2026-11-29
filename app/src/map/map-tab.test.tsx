import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { row } from "@/checks/fixture";
import { state } from "@/map/fixture";
import { MapTab } from "@/map/map-tab";
import { useChecks } from "@/stores/checks";
import { useUi } from "@/stores/ui";

vi.mock("@/bindings", () => ({
  commands: {
    mapState: () => Promise.resolve({ status: "ok", data: state() }),
    mapPopOut: () => Promise.resolve({ status: "ok", data: null }),
    mapHere: () =>
      Promise.resolve({
        status: "ok",
        data: { map: "FakeKeep", at: [5, 0, 7], floor: "B1", yaw: 0 },
      }),
    mapUnfound: () => Promise.resolve({ status: "ok", data: ["FakeKeep"] }),
    checksDetails: () =>
      Promise.resolve({
        status: "ok",
        data: { needs: [], missing: [], ways_in: [] },
      }),
  },
  events: {},
}));

afterEach(() => {
  cleanup();
  useUi.setPath("checks.filter", "all");
  useUi.setPath("hideUnmapped", false);
});

/** The tab on Fake Field, with check 1 in logic and check 2 out of it. */
async function open() {
  useChecks.setState({
    loaded: true,
    id: 7,
    rows: [
      row("1", "Fake Field", "Near", { status: "in_logic" }),
      row("2", "Fake Field", "Far", { status: "out_of_logic" }),
      row("3", "Fake Field", "Gift"),
    ],
  });
  render(<MapTab />);
  await screen.findByRole("img", { name: "World map" });
  fireEvent.click(screen.getByRole("button", { name: "Fake Field" }));
  await screen.findByRole("img", { name: "Map of Fake Field" });
}

test("pins take the Checks tab's status colours", async () => {
  await open();
  const colour = (name: string) =>
    screen.getByRole("button", { name }).getAttribute("class");
  expect(colour("Near, Available")).toContain("text-info-ink");
  expect(colour("Far, Unavailable")).toContain("text-danger");
});

test("the Map tab's filter is the Checks tab's", async () => {
  await open();
  fireEvent.click(
    screen.getByRole("button", { name: "Available", pressed: false }),
  );
  expect(useUi.getState().checks.filter).toBe("logic");
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: /^Far/ })).toBeNull(),
  );
  useUi.setPath("checks.filter", "all");
  await screen.findByRole("button", { name: /^Far/ });
});

test("a check with no pin is listed off the map, and picks its check", async () => {
  await open();
  fireEvent.click(screen.getByRole("button", { name: "Gift" }));
  expect(useChecks.getState().picked).toBe("3");
});

test("Follow starts off in the tab, and takes the map to Link once on", async () => {
  await open();
  expect(
    within(screen.getByRole("img", { name: "Map of Fake Field" })).queryByText(
      "Link",
    ),
  ).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Follow" }));
  await screen.findByRole("button", { name: "Following" });
  const map = await screen.findByRole("img", { name: "Map of Fake Keep" });
  expect(within(map).getByText("Link")).toBeTruthy();
  fireEvent.doubleClick(map);
  await screen.findByRole("button", { name: "Follow", pressed: false });
  expect(within(map).getByText("Link")).toBeTruthy();
});

test("a dungeon whose map Link hasn't found loses its floors, once hiding is on", async () => {
  await open();
  fireEvent.click(screen.getByRole("button", { name: "Follow" }));
  const map = await screen.findByRole("img", { name: "Map of Fake Keep" });
  const floors = () =>
    [...map.querySelectorAll("image")].filter((i) =>
      i.getAttribute("href")?.includes("FakeKeep"),
    );
  expect(floors().length).toBeGreaterThan(0);
  fireEvent.click(
    screen.getByRole("button", {
      name: "Hide dungeons until their map is found",
    }),
  );
  await screen.findByText("Map not found yet");
  expect(floors()).toEqual([]);
  expect(within(map).getByText("Link")).toBeTruthy();
});
