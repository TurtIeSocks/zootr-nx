import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import {
  type Cell,
  commands,
  type GoalCard,
  type GoalCards,
  type GoalView,
  type SettingDef,
} from "@/bindings";
import { full } from "@/lib/config";
import { RequestProvider } from "@/lib/request-provider";
import { useConfig } from "@/stores/config";
import { toggleDef } from "@/test/fixtures";
import { GoalBuilder } from "./goal-builder";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const goal: SettingDef = {
  ...toggleDef("bridge-goal", { group: "Win", label: "Bridge Goal" }),
  kind: { type: "goal", default: "" },
};

const card = (patch: Partial<GoalCard>): GoalCard => ({
  items: {},
  bosses: [],
  groups: {},
  hearts: 0,
  ...patch,
});

const STONES = card({ items: { "zora-sapphire": 1 }, groups: { stones: 2 } });
const MEDALS = card({ groups: { medallions: 6 } });

const soul: Cell = {
  section: "Souls",
  label: "Gohma's Soul",
  icon: "FakeSoul",
  glyph: "soul",
  tier: 1,
  tiers: 1,
  count: null,
  row: null,
  hidden: true,
};

/** The grid, with one Stones tile so the stones' stepper draws. */
const view: GoalView = {
  items: {
    sections: [{ section: "Stones", column: 1, width: 3, shown: true }],
    cells: [
      {
        ...soul,
        section: "Stones",
        label: "Zora Sapphire",
        tier: 0,
        hidden: false,
      },
    ],
    caps: [null],
    staged: [false],
    status: [],
    locked: [null],
    bars: [],
  },
  steps: [{ group: "stones", section: "Stones", of: 3 }],
};

/** Opens the builder on `cards`, every save and text call recorded. */
function open(cards: GoalCards) {
  useConfig.setPath("schema", [goal]);
  useConfig.setPath("config", full({ settings: { "bridge-goal": "fake" } }));
  vi.spyOn(commands, "goalCards").mockResolvedValue({
    status: "ok",
    data: cards,
  });
  vi.spyOn(commands, "goalView").mockResolvedValue({
    status: "ok",
    data: view,
  });
  const text = vi
    .spyOn(commands, "goalText")
    .mockResolvedValue({ status: "ok", data: "written" });
  const saved = vi
    .spyOn(commands, "setConfig")
    .mockResolvedValue({ status: "ok", data: [] });
  render(
    <RequestProvider>
      <GoalBuilder def={goal} disabled={false} />
    </RequestProvider>,
  );
  return { text, saved };
}

const shown = (c: GoalCard, reads: string, leftOut: string[] = []) => ({
  card: c,
  reads,
  left_out: leftOut,
  held: [],
});

test("two cards draw with an or between, and removing one writes the other", async () => {
  const { text, saved } = open({
    kind: "Cards",
    cards: [
      shown(STONES, "Zora's Sapphire and any 2 of the 3 stones"),
      shown(MEDALS, "All 6 medallions"),
    ],
  });
  await screen.findByText("All 6 medallions");
  expect(screen.getByText("or")).toBeTruthy();

  const remove = screen.getAllByRole("button", { name: "Remove" })[0];
  await act(async () => fireEvent.click(remove as HTMLElement));
  await waitFor(() => expect(text).toHaveBeenCalledWith([MEDALS]));
  await waitFor(() => expect(saved).toHaveBeenCalled());
  expect(saved.mock.calls.at(-1)?.[0].settings?.["bridge-goal"]).toBe(
    "written",
  );
});

test("a new card is saved after the others, and Save waits for a pick", async () => {
  const { text } = open({
    kind: "Cards",
    cards: [shown(MEDALS, "All 6 medallions")],
  });
  fireEvent.click(await screen.findByRole("button", { name: "Add a goal" }));
  const save = await screen.findByRole("button", { name: "Save" });
  expect(save.hasAttribute("disabled")).toBe(true);

  fireEvent.click(await screen.findByRole("button", { name: "More Stones" }));
  fireEvent.click(screen.getByRole("button", { name: "More Stones" }));
  expect(save.hasAttribute("disabled")).toBe(false);

  await act(async () => fireEvent.click(save));
  await waitFor(() =>
    expect(text).toHaveBeenCalledWith([
      MEDALS,
      card({ groups: { stones: 2 } }),
    ]),
  );
});

test("a card the settings leave a pick out of says so", async () => {
  open({
    kind: "Cards",
    cards: [
      shown(card({ items: { "gohma-soul": 1 } }), "Gohma's Soul", [
        "Gohma's Soul",
      ]),
    ],
  });
  expect(
    await screen.findByText(/The settings leave out Gohma's Soul/),
  ).toBeTruthy();
});

test("a goal past the cards reads read-only, with Rebuild", async () => {
  open({
    kind: "ReadOnly",
    reads: "Any 3 of: a, b, c, d, e, f",
    why: "it opens as more than 8 cards",
  });
  expect(await screen.findByText("it opens as more than 8 cards")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Add a goal" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Rebuild" }));
  expect(await screen.findByRole("button", { name: "Save" })).toBeTruthy();
});
