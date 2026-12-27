import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import {
  commands,
  type DevCard,
  type DevLogic,
  type DevSets,
  type RuleLine,
} from "@/bindings";
import type { DevView } from "@/features/map-view/dev-view";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { Waterfall } from "@/features/map-view/waterfall";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const ok = <T,>(data: T) => Promise.resolve({ status: "ok" as const, data });

const line = (
  what: string,
  path: string,
  at: number,
  patch: Partial<RuleLine> = {},
): RuleLine => ({
  what,
  needs: "always",
  why: "",
  evidence: [],
  guess: false,
  yours: true,
  at: { path, line: at },
  ...patch,
});

const ROOM = "areas/fake-hill/room-01-fake-hall";

/** A check in one room, yours over a derived entry, one derived link in,
 * and a scrub's word added by code. */
const card = (disk: boolean): DevCard => ({
  disk,
  fall: {
    rule: "yours",
    place: {
      name: "Fake Hill",
      folder: "areas/fake-hill",
      derived: true,
      at: { path: "areas/fake-hill/place.toml", line: 1 },
    },
    area: [
      line(
        "exit from fake-field to fake-hill",
        "areas/fake-hill/links.toml",
        4,
      ),
    ],
    copies: [
      {
        leaf: ROOM,
        name: "Fake Hall",
        live: true,
        ways: [],
        links: [
          {
            line: line(
              "link from Fake Gate by walk",
              `${ROOM}/links.derived.toml`,
              9,
              {
                yours: false,
                guess: true,
              },
            ),
            leaf: "areas/fake-hill/room-00-fake-gate",
            from_room: 0,
            from: "a",
            to: 1,
            to_part: "a",
            via: "walk",
            off: false,
            both_ages: null,
            ends: null,
            asks: { chips: [], rest: "always" },
            names: [],
          },
        ],
        check: line("check", `${ROOM}/checks.toml`, 3, { needs: "bombs" }),
        replaced: line("check", `${ROOM}/checks.derived.toml`, 7, {
          needs: "hammer",
          yours: false,
        }),
      },
    ],
    hand: null,
    mark: null,
  },
  added: [
    {
      what: "its kind's word",
      word: "stun-scrub",
      code: "scrubs::of",
      needs: "fake-need",
      at: { path: "crates/zootr-logic/src/logic/added.rs", line: 128 },
    },
  ],
  added_error: null,
  seed: null,
});

const SETS: DevSets = {
  sets: [[{ name: "Fake Bombs", count: 1 }]],
  capped: false,
  seed: null,
  dealt: true,
  in_logic: null,
};

const sets = () =>
  vi.spyOn(commands, "devCheckSets").mockImplementation(() => ok(SETS));

const logic: DevLogic = { disk: true, error: null, rules: {}, version: 1 };

function draw(disk: boolean, reload = vi.fn()) {
  vi.spyOn(commands, "devCheckCard").mockImplementation(() => ok(card(disk)));
  sets();
  const view: DevView = {
    on: true,
    undealt: new Set(),
    pinned: new Set(),
    logic: { ...logic, disk },
    reload,
  };
  render(
    <PanelContext value={createPanel({ dev: view })}>
      <Waterfall hash="42" />
    </PanelContext>,
  );
  return reload;
}

test("the card reads its logic top down, each line where it's written", async () => {
  draw(true);
  await screen.findByText("1. Area");
  for (const step of [
    "2. Room or map",
    "3. Check",
    "4. Added by code",
    "5. Summed up",
  ])
    expect(screen.getByText(step)).toBeTruthy();
  expect(await screen.findByText("Fake Bombs")).toBeTruthy();
  expect(
    screen.getByText("As a seed with every shuffle on asks it."),
  ).toBeTruthy();
  expect(screen.getByText("areas/fake-hill/links.toml:4")).toBeTruthy();
  expect(screen.getByText(`${ROOM}/checks.toml:3`)).toBeTruthy();
  const struck = screen
    .getByText(`${ROOM}/checks.derived.toml:7`)
    .closest("[data-struck]");
  expect(within(struck as HTMLElement).getByText("hammer")).toBeTruthy();
  expect(screen.getByText("stun-scrub")).toBeTruthy();
  expect(screen.getByText("scrubs::of")).toBeTruthy();
  const open = vi.spyOn(commands, "devOpen").mockImplementation(() => ok(null));
  fireEvent.click(
    screen.getByRole("button", {
      name: "Open crates/zootr-logic/src/logic/added.rs:128",
    }),
  );
  await waitFor(() =>
    expect(open).toHaveBeenCalledWith(
      "crates/zootr-logic/src/logic/added.rs",
      128,
      true,
    ),
  );
});

test("yours takes no override, a derived link does, and then the logic reads again", async () => {
  const reload = draw(true);
  await screen.findByText("1. Area");
  expect(
    screen.queryByRole("button", { name: /Override the check/ }),
  ).toBeNull();
  const write = vi
    .spyOn(commands, "devOverrideLink")
    .mockImplementation(() => ok(null));
  fireEvent.click(
    screen.getByRole("button", {
      name: "Override link from Fake Gate by walk",
    }),
  );
  await waitFor(() =>
    expect(write).toHaveBeenCalledWith(
      "areas/fake-hill/room-00-fake-gate",
      "a",
      1,
      "a",
      "walk",
    ),
  );
  await waitFor(() => expect(reload).toHaveBeenCalled());
});

test("a derived check offers an override into its leaf", async () => {
  vi.spyOn(commands, "devCheckCard").mockImplementation(() => {
    const c = card(true);
    const [copy] = c.fall.copies;
    if (!copy) throw new Error("the card has a copy");
    copy.check = line("check", `${ROOM}/checks.derived.toml`, 7, {
      yours: false,
    });
    copy.replaced = null;
    return ok(c);
  });
  sets();
  const write = vi
    .spyOn(commands, "devOverrideCheck")
    .mockImplementation(() => ok(null));
  render(
    <PanelContext
      value={createPanel({
        dev: { on: true, undealt: new Set(), pinned: new Set(), logic },
      })}
    >
      <Waterfall hash="42" />
    </PanelContext>,
  );
  fireEvent.click(
    await screen.findByRole("button", {
      name: "Override the check in Fake Hall",
    }),
  );
  await waitFor(() => expect(write).toHaveBeenCalledWith("42", ROOM));
});

test("a moved place's check and link offer no override", async () => {
  vi.spyOn(commands, "devCheckCard").mockImplementation(() => {
    const c = card(true);
    const [copy] = c.fall.copies;
    if (!copy) throw new Error("the card has a copy");
    copy.check = line("check", `${ROOM}/checks.drawn.toml`, 7, {
      yours: false,
    });
    copy.replaced = null;
    for (const l of copy.links) l.line.at.path = `${ROOM}/links.drawn.toml`;
    return ok(c);
  });
  sets();
  render(
    <PanelContext
      value={createPanel({
        dev: { on: true, undealt: new Set(), pinned: new Set(), logic },
      })}
    >
      <Waterfall hash="42" />
    </PanelContext>,
  );
  await screen.findByText("1. Area");
  expect(screen.queryByRole("button", { name: /^Override / })).toBeNull();
  expect(
    screen.getAllByRole("button", { name: /^Open .*drawn\.toml/ }).length,
  ).toBeGreaterThan(1);
});

test("the built-in copy opens and overrides nothing", async () => {
  draw(false);
  await screen.findByText("1. Area");
  expect(screen.getByText(/the built-in copy/)).toBeTruthy();
  expect(screen.queryByRole("button", { name: /^Open / })).toBeNull();
  expect(screen.queryByRole("button", { name: /^Override / })).toBeNull();
});

test("an installed seed's settings are what the code's pieces are read for", async () => {
  vi.spyOn(commands, "devCheckCard").mockImplementation(() =>
    ok({ ...card(true), seed: { id: 12, name: "Fake Run" } }),
  );
  sets();
  render(
    <PanelContext
      value={createPanel({
        dev: { on: true, undealt: new Set(), pinned: new Set(), logic },
      })}
    >
      <Waterfall hash="42" />
    </PanelContext>,
  );
  expect(await screen.findByText("As seed 12, Fake Run asks it.")).toBeTruthy();
});

test("a check the seed doesn't deal reads every step of its logic", async () => {
  vi.spyOn(commands, "devCheckCard").mockImplementation(() =>
    ok({ ...card(true), seed: { id: 12, name: "Fake Run" } }),
  );
  vi.spyOn(commands, "devCheckSets").mockImplementation(() =>
    ok({
      ...SETS,
      sets: [],
      seed: { id: 12, name: "Fake Run" },
      dealt: false,
      in_logic: false,
    }),
  );
  render(
    <PanelContext
      value={createPanel({
        dev: { on: true, undealt: new Set(["42"]), pinned: new Set(), logic },
      })}
    >
      <Waterfall hash="42" />
    </PanelContext>,
  );
  expect(
    await screen.findByText("seed 12, Fake Run doesn't deal it: no sets."),
  ).toBeTruthy();
  expect(screen.getByText("areas/fake-hill/links.toml:4")).toBeTruthy();
  for (const step of [
    "1. Area",
    "2. Room or map",
    "3. Check",
    "4. Added by code",
  ])
    expect(screen.getByText(step)).toBeTruthy();
  expect(screen.getByText(`${ROOM}/links.derived.toml:9`)).toBeTruthy();
  expect(screen.getByText(`${ROOM}/checks.toml:3`)).toBeTruthy();
  expect(screen.getByText("stun-scrub")).toBeTruthy();
});
