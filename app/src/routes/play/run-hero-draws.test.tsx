import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { act, cleanup, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands } from "@/bindings";
import { ROUTE, useRoute } from "@/stores/route";
import { useSeeds } from "@/stores/seeds";
import { runRow, summary } from "@/test/fixtures";
import { showRun, TARGET } from "@/test/run-play";

// The AP client is not under test: it would listen on the window's events.
vi.mock("@/stores/ap", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/stores/ap")>()),
  init: vi.fn(() => Promise.resolve()),
}));

/** How often the hero's card drew: it wraps its subtree in the one
 * request provider that has no `inline`, and draws it with the card. */
const drawn = vi.hoisted(() => ({ cards: 0 }));
vi.mock("@/lib/request-provider", async (original) => {
  const real = await original<typeof import("@/lib/request-provider")>();
  return {
    ...real,
    RequestProvider: (
      props: React.ComponentProps<typeof real.RequestProvider>,
    ) => {
      if (!props.inline) drawn.cards++;
      return real.RequestProvider(props);
    },
  };
});

beforeEach(() => {
  mockIPC(() => {});
  vi.spyOn(commands, "apState").mockResolvedValue({
    status: "offline",
    log: [],
  });
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearMocks();
  useRoute.setState(ROUTE);
});

test("the game starting the run draws its Playing badge, not the card around it", () => {
  showRun(
    runRow(
      { id: "fake-run", name: "FakeRun", target: TARGET.name },
      { state: "started", seed: summary({ id: 4 }) },
    ),
  );
  const before = drawn.cards;
  // The counter sees a draw at all.
  expect(before).toBeGreaterThan(0);
  expect(screen.queryByText("Playing")).toBeNull();
  const target = { name: "Emu", app: true, mod_dir: true, running: true };
  act(() =>
    useSeeds.setPath("status", {
      game: true,
      targets: [{ ...target, run: "fake-run" }],
    }),
  );
  expect(screen.getByText("Playing")).toBeTruthy();
  expect(drawn.cards - before).toBe(0);
});
