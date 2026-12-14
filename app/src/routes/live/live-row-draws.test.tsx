import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { LogScope } from "@/components/log-view/log-scope";
import type { Row } from "@/lib/live/rows";
import { RequestProvider } from "@/lib/request-provider";
import { LiveRow } from "@/routes/live/live-row";

vi.mock("@/bindings", () => ({ commands: {} }));

/** How often the row itself drew. */
const drawn = vi.hoisted(() => ({ row: 0 }));
vi.mock("@/components/log-view/use-selection", async (original) => {
  const real =
    await original<typeof import("@/components/log-view/use-selection")>();
  return {
    ...real,
    useLine: (id: number) => {
      drawn.row++;
      return real.useLine(id);
    },
  };
});

const ROW: Row = {
  id: 1,
  at: 0,
  save: false,
  change: {
    hash: 1,
    name: "#00000001",
    kind: "u8",
    change: "1 → 2",
  } as Row["change"],
};

afterEach(cleanup);

test("opening the label editor draws the name cell, not the row", async () => {
  render(
    <LogScope>
      <RequestProvider>
        <LiveRow row={ROW} />
      </RequestProvider>
    </LogScope>,
  );
  const before = drawn.row;
  await act(async () =>
    fireEvent.click(screen.getByRole("button", { name: "#00000001" })),
  );
  expect(screen.getByRole("textbox")).toBeTruthy();
  expect(drawn.row - before).toBe(0);
});
