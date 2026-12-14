import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { full } from "@/lib/config";
import { RequestProvider } from "@/lib/request-provider";
import { useConfig } from "@/stores/config";
import { SavedSets } from "./saved-sets";

/** How often the select drew: typing a name must leave it alone. */
const drawn = vi.hoisted(() => ({ selects: 0 }));
vi.mock("@/components/ui/select", async (original) => {
  const real = await original<typeof import("@/components/ui/select")>();
  return {
    ...real,
    Select: (props: React.ComponentProps<typeof real.Select>) => {
      drawn.selects++;
      return real.Select(props);
    },
  };
});

const words = {
  label: "Saved Plandos",
  hint: "Kept pins",
  noun: "plando",
  unit: "pin",
  empty: "No pins yet",
  unsaved: "Not saved",
};

beforeEach(() => {
  useConfig.setPath(
    "config",
    full({
      place: { a: 1 },
      plandos: { Kept: { a: 1 } },
    } as never),
  );
});
afterEach(cleanup);

test("typing a name draws the name field, not the select", () => {
  render(
    <RequestProvider>
      <SavedSets kind="place" id="sets" words={words} />
    </RequestProvider>,
  );
  const before = drawn.selects;
  expect(before).toBeGreaterThan(0);
  const input = screen.getByLabelText("Plando name") as HTMLInputElement;
  expect(input.value).toBe("Kept");
  fireEvent.change(input, { target: { value: "Other" } });
  expect(input.value).toBe("Other");
  expect(drawn.selects - before).toBe(0);
  act(() => {});
});
