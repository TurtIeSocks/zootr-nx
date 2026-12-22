import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { BootRow } from "@/bindings";
import { AgentRuns } from "@/routes/agent-runs/agent-runs";
import { useBoots } from "@/stores/boots";
import { ROUTE, useRoute } from "@/stores/route";

const ok = (data: unknown) => Promise.resolve({ status: "ok", data });

const backend = {
  boots: vi.fn((): unknown => ok([])),
  bootReveal: vi.fn((_id: string) => ok(null)),
};

vi.mock("@/bindings", () => ({
  commands: {
    boots: () => backend.boots(),
    bootReveal: (id: string) => backend.bootReveal(id),
  },
}));

const NOW = Math.floor(Date.now() / 1000);

const boot = (id: string, patch: Partial<BootRow> = {}): BootRow => ({
  id,
  played: {
    target: "slot",
    session: "fake-session",
    from: null,
    seed: { id: 7, name: "fake kick", note: "Kick it\nthen look" },
  },
  started: NOW,
  saved: NOW,
  found: { found: 3, total: 412 },
  ...patch,
});

afterEach(() => {
  cleanup();
  useBoots.setState({ loaded: false, rows: [], error: undefined });
  useRoute.setState(ROUTE);
  vi.clearAllMocks();
});

async function show(...rows: BootRow[]) {
  backend.boots.mockReturnValue(ok(rows));
  await act(async () => render(<AgentRuns />));
}

test("a row says what was played, by whom and how far, and opens its tracker", async () => {
  await show(boot("a"));
  const row = screen.getByRole("article");
  for (const said of [
    "fake kick",
    "Kick it",
    "slot · fake-session",
    /^Started today /,
    / · 3 of 412$/,
  ])
    expect(within(row).getByText(said)).toBeTruthy();
  fireEvent.click(screen.getByText("fake kick"));
  expect(useRoute.getState()).toMatchObject({
    tab: "Checks",
    run: null,
    boot: "a",
  });
});

test("a boot whose seed is gone, or with no record, has its save folder alone", async () => {
  await show(
    boot("a", {
      played: { target: "slot", session: "", from: "kept", seed: null },
      saved: null,
      found: null,
    }),
    boot("2026-01-02-030405-new", { played: null, found: null }),
  );
  expect(screen.getByRole("heading", { name: "kept" })).toBeTruthy();
  expect(screen.getByText("Seed not in History")).toBeTruthy();
  expect(screen.getByText("Never saved")).toBeTruthy();
  expect(
    screen.getByRole("heading", { name: "2026-01-02-030405-new" }),
  ).toBeTruthy();
  const buttons = screen.getAllByRole("button");
  expect(buttons).toHaveLength(2);
  fireEvent.click(buttons[1] as HTMLElement);
  expect(backend.bootReveal).toHaveBeenCalledWith("2026-01-02-030405-new");
});

test("the page reads the boots again when the window gets focus", async () => {
  await show();
  expect(
    screen.getByText("No agent has played on this machine yet"),
  ).toBeTruthy();
  backend.boots.mockReturnValue(ok([boot("a")]));
  await act(async () => window.dispatchEvent(new Event("focus")));
  expect(screen.getByText("fake kick")).toBeTruthy();
});
