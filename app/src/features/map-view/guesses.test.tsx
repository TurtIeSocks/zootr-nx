import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands, type DevRooms, type LinkLine } from "@/bindings";
import { deselect, NO_GUESS, pickOf } from "@/features/map-view/dev-picks";
import { GuessInView } from "@/features/map-view/guess-in-view";
import { countOf, guessesOf, showGuess } from "@/features/map-view/guesses";
import { PanelSide } from "@/features/map-view/panel-side";
import { PanelContext } from "@/features/map-view/panel-store";
import { useChecks } from "@/stores/checks";
import {
  HALL,
  link,
  mock,
  ok,
  panel,
  part,
  ROOMS,
  unfolded,
} from "@/test/room-card";

/** The keep's map, as the panel shows it. */
const MAP = "FakeKeep";

/** The hall's fixture with its ledge joined both ways, neither reviewed. */
const DATA: DevRooms = {
  ...ROOMS,
  links: [
    link([2, "a", HALL], [2, "b"], "jump", "hookshot", true),
    link([2, "b", HALL], [2, "a"], "jump", "hookshot", true),
    link([2, "a", HALL], [3, "a"], "walk", "bombs", true),
    link([2, "b", HALL], [3, "a"], "drop", "always"),
  ],
};

beforeEach(() => {
  unfolded();
  Element.prototype.scrollIntoView = vi.fn();
  showGuess(MAP);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  useChecks.setState({ picked: null });
});

const show = (version: number, rooms = DATA) => {
  mock(rooms);
  render(
    <PanelContext value={panel(version)}>
      <PanelSide />
    </PanelContext>,
  );
  return screen.findByRole("list", { name: "Guesses" });
};

const shownId = () => pickOf(useChecks.getState().picked)?.id;

test("a pair of links is one guess, and reviewed ones are none", () => {
  const { links, checks, switches } = guessesOf(DATA);
  expect(links.map((l) => [l.link.from, l.link.to_part, !!l.back])).toEqual([
    ["a", "b", true],
    ["a", "a", false],
  ]);
  expect(checks).toHaveLength(0);
  expect(switches.map((s) => s.entry.name)).toEqual(["switch:fake-gate"]);
  expect(countOf(guessesOf(DATA))).toBe(3);
});

test("two ways that ask different things are two guesses", () => {
  const links = DATA.links.map((l, i) =>
    i === 1 ? { ...l, line: { ...l.line, needs: "bow" } } : l,
  );
  expect(guessesOf({ ...DATA, links }).links).toHaveLength(3);
});

test("a place that's derived lists none: there's nothing to approve", () => {
  const rooms = DATA.rooms.map((r) => ({ ...r, drawn: false }));
  expect(countOf(guessesOf({ ...DATA, rooms }))).toBe(0);
});

test("a click shows a guess with its rule, and another puts it away", async () => {
  const list = await show(701);
  const row = within(list).getByRole("button", { name: /↔/ });
  expect(screen.queryByDisplayValue("hookshot")).toBeNull();
  fireEvent.click(row);
  expect(shownId()).toBe("2:a>2:b:jump");
  expect(await screen.findByDisplayValue("hookshot")).toBeTruthy();
  fireEvent.click(row);
  expect(shownId()).toBe(NO_GUESS);
});

test("approving a pair approves both ways, and goes on to the next", async () => {
  const review = vi
    .spyOn(commands, "devReview")
    .mockImplementation(() => ok(null));
  const list = await show(702);
  fireEvent.click(within(list).getByRole("button", { name: /↔/ }));
  fireEvent.click(
    within(list).getByRole("button", { name: /^Approve the link .* by jump$/ }),
  );
  await waitFor(() => expect(review).toHaveBeenCalledTimes(2));
  expect(review.mock.calls.map(([e]) => e)).toMatchObject([
    { kind: "link", at: { from: "a", to_part: "b" } },
    { kind: "link", at: { from: "b", to_part: "a" } },
  ]);
  await waitFor(() => expect(shownId()).toBe("2:a>3:a:walk"));
});

test("deleting one that isn't shown leaves the one that is", async () => {
  const gone = vi
    .spyOn(commands, "devDeleteLink")
    .mockImplementation(() => ok(null));
  const list = await show(703);
  fireEvent.click(within(list).getByRole("button", { name: /↔/ }));
  fireEvent.click(
    within(list).getByRole("button", { name: /^Delete the link .* by walk$/ }),
  );
  await waitFor(() => expect(gone).toHaveBeenCalledTimes(1));
  expect(shownId()).toBe("2:a>2:b:jump");
});

test("a click on the bare map keeps the list and puts the guess away", () => {
  showGuess(MAP, "2:a>2:b:jump");
  deselect();
  expect(useChecks.getState().picked).toBe(`guesses:${MAP}#${NO_GUESS}`);
});

test("with none left the card says so", async () => {
  mock({ rooms: [part(2, "a", HALL)], links: [] });
  render(
    <PanelContext value={panel(704)}>
      <PanelSide />
    </PanelContext>,
  );
  expect(await screen.findByText(/Nothing left to review/)).toBeTruthy();
});

test("the map goes in to a link's middle once it's shown, and to one far across no closer than it's long", async () => {
  const bring = vi.fn();
  const placed = (to: [number, number]) => ({
    ...DATA,
    links: DATA.links.map((l) => ({ ...l, ends: [[10, 20], to] }) as LinkLine),
  });
  const view = async (version: number, to: [number, number]) => {
    mock(placed(to));
    showGuess(MAP);
    const { unmount } = render(
      <PanelContext value={panel(version)}>
        <GuessInView
          level={{ area: "FakeKeep", age: 0, floor: "1F" }}
          onLevel={() => {}}
          bring={bring}
        />
      </PanelContext>,
    );
    expect(bring).not.toHaveBeenCalled();
    act(() => showGuess(MAP, "2:a>2:b:jump"));
    await waitFor(() => expect(bring).toHaveBeenCalledTimes(1));
    unmount();
    return bring.mock.calls.splice(0)[0];
  };
  expect(await view(705, [14, 20])).toEqual([[12, 0, 20], 50]);
  expect(await view(706, [50, 20])).toEqual([[30, 0, 20], 160]);
});
