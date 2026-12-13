import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { dropTargetsDraft } from "@/features/targets/targets-cards";
import { TargetsPane } from "@/features/targets/targets-pane";
import { full } from "@/lib/config";
import { useConfig } from "@/stores/config";
import { useSeeds } from "@/stores/seeds";

/** How often the form, its cards and their fields drew: a card ends its
 * buttons with a trash icon, only the form draws the page header, and
 * every field draws a labelled `Field`. */
const draws = vi.hoisted(() => ({ cards: 0, form: 0, fields: 0 }));
vi.mock("lucide-react", async (original) => {
  const real = await original<typeof import("lucide-react")>();
  return {
    ...real,
    Trash2: (props: object) => {
      draws.cards++;
      return <real.Trash2 {...props} />;
    },
  };
});
vi.mock("@/components/field", async (original) => {
  const real = await original<typeof import("@/components/field")>();
  return {
    ...real,
    Field: (props: Parameters<typeof real.Field>[0]) => {
      draws.fields++;
      return <real.Field {...props} />;
    },
  };
});
vi.mock("@/components/page-header", async (original) => {
  const real = await original<typeof import("@/components/page-header")>();
  return {
    ...real,
    PageHeader: (props: Parameters<typeof real.PageHeader>[0]) => {
      draws.form++;
      return <real.PageHeader {...props} />;
    },
  };
});

vi.mock("@/bindings", () => ({ commands: {} }));

beforeEach(() => {
  useSeeds.setPath("status", { game: true, targets: [] });
  useConfig.setPath(
    "config",
    full({
      targets: ["FakeOne", "FakeTwo", "FakeThree"].map((name) => ({
        name,
        app: "/a",
        mod_dir: "/m",
      })),
    }),
  );
});

afterEach(() => {
  cleanup();
  dropTargetsDraft();
});

test("a keystroke in one card draws neither the form nor the other cards", () => {
  render(<TargetsPane />);
  // The counters see a draw at all: one form, three cards.
  expect(draws.form).toBeGreaterThan(0);
  expect(draws.cards).toBeGreaterThanOrEqual(3);
  const name = screen.getByDisplayValue("FakeTwo");
  // The first edit shows the unsaved bar, which is the form's neighbour.
  fireEvent.change(name, { target: { value: "FakeTwo 1" } });
  const before = { ...draws };
  fireEvent.change(name, { target: { value: "FakeTwo 12" } });
  fireEvent.change(name, { target: { value: "FakeTwo 123" } });
  expect((name as HTMLInputElement).value).toBe("FakeTwo 123");
  expect(draws.form - before.form).toBe(0);
  // One draw per keystroke, the edited card's own: the other two stay put.
  expect(draws.cards - before.cards).toBe(2);
});

test("a keystroke in one field draws only that field", () => {
  render(<TargetsPane />);
  const app = screen.getAllByDisplayValue("/a")[1] as HTMLInputElement;
  // The first edit flips the card's Copy and Download off, which its
  // buttons draw.
  fireEvent.change(app, { target: { value: "/a1" } });
  const before = { ...draws };
  fireEvent.change(app, { target: { value: "/a12" } });
  fireEvent.change(app, { target: { value: "/a123" } });
  expect(app.value).toBe("/a123");
  // The counter sees a field draw: the edited one, once a keystroke.
  expect(draws.fields - before.fields).toBe(2);
  expect(draws.cards - before.cards).toBe(0);
  expect(draws.form - before.form).toBe(0);
});
