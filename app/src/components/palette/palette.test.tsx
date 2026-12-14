import {
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/react";
import { Box } from "lucide-react";
import { useState } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { Palette } from "@/components/palette/palette";
import type {
  PaletteGroup,
  PaletteItem,
} from "@/components/palette/palette.types";
import { useShell } from "@/stores/shell";

/** How often the footer drew: a keystroke in the field must leave it
 * alone. */
const drawn = vi.hoisted(() => ({ keys: 0 }));
vi.mock("@/components/palette/keys", async (original) => {
  const real = await original<typeof import("@/components/palette/keys")>();
  return {
    ...real,
    Keys: (props: React.ComponentProps<typeof real.Keys>) => {
      drawn.keys++;
      return real.Keys(props);
    },
  };
});

beforeEach(() => useShell.setState({}, true));
afterEach(cleanup);

const GROUPS = [
  { id: "a", title: "Alpha" },
  { id: "b", title: "Beta" },
];

const item = (id: string, group: string, extra: Partial<PaletteItem> = {}) =>
  ({ id, group, icon: Box, title: id, ...extra }) satisfies PaletteItem;

/** A palette over `items`, the query kept in state. */
// biome-ignore lint/style/useComponentExportOnlyModules: a test file never hot reloads
function Harness({
  items,
  onRun = () => {},
  onClose = () => {},
}: {
  items: PaletteItem[];
  onRun?: (i: PaletteItem) => void;
  onClose?: () => void;
}) {
  const [query, setQuery] = useState("");
  const [scope, setScope] = useState<PaletteGroup>();

  return (
    <Palette
      where="find"
      label="Search"
      placeholder=""
      hint="Type something"
      query={query}
      onQuery={setQuery}
      scope={scope}
      onScope={setScope}
      groups={GROUPS}
      items={items}
      cap={2}
      onRun={onRun}
      onClose={onClose}
    />
  );
}

const field = () => screen.getByRole("textbox", { name: "Search" });
const type = (q: string) => fireEvent.change(field(), { target: { value: q } });
const current = () =>
  screen
    .getAllByRole("button")
    .find((b) => b.getAttribute("aria-current") === "true")?.textContent;

test("says the hint with nothing typed, and No matches with nothing found", () => {
  render(<Harness items={[]} />);
  expect(screen.getByText("Type something")).toBeTruthy();
  type("zz");
  expect(screen.getByText("No matches")).toBeTruthy();
});

test("groups list in order, capped, counting the rest", () => {
  render(
    <Harness
      items={[
        item("b1", "b"),
        item("a1", "a"),
        item("a2", "a"),
        item("a3", "a"),
        item("a4", "a"),
      ]}
    />,
  );
  const alpha = within(screen.getByRole("list", { name: "Alpha" }));
  expect(alpha.getAllByRole("button").map((b) => b.textContent)).toEqual([
    "a1",
    "a2",
  ]);
  expect(screen.getByText("+2 more")).toBeTruthy();
  expect(screen.getAllByRole("heading").map((h) => h.textContent)).toEqual([
    "Alpha",
    "Beta",
  ]);
});

const rows = (name: string) =>
  within(screen.getByRole("list", { name }))
    .getAllByRole("button")
    .map((b) => b.textContent);

test("a lone group shows every row, past the cap", () => {
  render(
    <Harness items={[item("a1", "a"), item("a2", "a"), item("a3", "a")]} />,
  );
  expect(rows("Alpha")).toEqual(["a1", "a2", "a3"]);
  expect(screen.queryByText(/more/)).toBeNull();
});

test("+N more scopes to its group behind a chip, which Backspace or its x clears", () => {
  render(
    <Harness
      items={[
        item("a1", "a"),
        item("a2", "a"),
        item("a3", "a"),
        item("b1", "b"),
      ]}
    />,
  );
  fireEvent.click(screen.getByRole("button", { name: "+1 more" }));
  expect(screen.getByText("Alpha", { selector: "[data-scope]" })).toBeTruthy();
  expect(rows("Alpha")).toEqual(["a1", "a2", "a3"]);
  expect(screen.queryByRole("list", { name: "Beta" })).toBeNull();
  fireEvent.keyDown(field(), { key: "Backspace" });
  expect(screen.getByRole("list", { name: "Beta" })).toBeTruthy();

  fireEvent.click(screen.getByRole("button", { name: "+1 more" }));
  type("a");
  fireEvent.keyDown(field(), { key: "Backspace" });
  expect(screen.queryByRole("list", { name: "Beta" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Search everything" }));
  expect(screen.getByRole("list", { name: "Beta" })).toBeTruthy();
});

test("arrows move over the shown rows only; Enter runs; Esc closes", () => {
  const onRun = vi.fn();
  const onClose = vi.fn();
  render(
    <Harness
      items={[
        item("a1", "a"),
        item("a2", "a"),
        item("a3", "a"),
        item("b1", "b"),
      ]}
      onRun={onRun}
      onClose={onClose}
    />,
  );
  expect(current()).toBe("a1");
  fireEvent.keyDown(field(), { key: "ArrowDown" });
  fireEvent.keyDown(field(), { key: "ArrowDown" });
  expect(current()).toBe("b1");
  fireEvent.keyDown(field(), { key: "ArrowDown" });
  expect(current()).toBe("b1");
  fireEvent.keyDown(field(), { key: "Enter" });
  expect(onRun).toHaveBeenCalledWith(expect.objectContaining({ id: "b1" }));
  fireEvent.keyDown(field(), { key: "Escape" });
  expect(onClose).toHaveBeenCalled();
});

test("Enter runs the row a hover highlighted, and the next palette starts at the top", () => {
  const onRun = vi.fn();
  const view = render(
    <Harness items={[item("a1", "a"), item("a2", "a")]} onRun={onRun} />,
  );
  fireEvent.mouseMove(screen.getByRole("button", { name: "a2" }));
  fireEvent.keyDown(field(), { key: "Enter" });
  expect(onRun).toHaveBeenLastCalledWith(expect.objectContaining({ id: "a2" }));
  view.unmount();
  render(<Harness items={[item("a1", "a"), item("a2", "a")]} onRun={onRun} />);
  fireEvent.keyDown(field(), { key: "Enter" });
  expect(onRun).toHaveBeenLastCalledWith(expect.objectContaining({ id: "a1" }));
});

test("the arrows scroll the row they reach into view", () => {
  // jsdom has no scrollIntoView.
  const seen: string[] = [];
  HTMLElement.prototype.scrollIntoView = function (this: HTMLElement) {
    seen.push(this.textContent ?? "");
  };
  render(<Harness items={[item("a1", "a"), item("a2", "a")]} />);
  fireEvent.keyDown(field(), { key: "ArrowDown" });
  expect(seen.at(-1)).toBe("a2");
  // @ts-expect-error put jsdom back as it was
  delete HTMLElement.prototype.scrollIntoView;
});

test("hovering a row highlights it, and a new query starts at the top", () => {
  render(<Harness items={[item("a1", "a"), item("a2", "a")]} />);
  fireEvent.mouseMove(screen.getByRole("button", { name: "a2" }));
  expect(current()).toBe("a2");
  type("a");
  expect(current()).toBe("a1");
});

test("a row shows its trail, its title and its line, every word bolded", () => {
  render(
    <Harness
      items={[
        item("x", "a", {
          title: "Mod Folder",
          trail: ["App", "Targets"],
          body: "Check this folder first",
        }),
      ]}
    />,
  );
  type("folder app");
  const row = screen.getByRole("button", { name: /Mod Folder/ });
  expect(row.textContent).toBe(
    "App › Targets › Mod FolderCheck this folder first",
  );
  expect(
    within(row)
      .getAllByText(/^(folder|App)$/i)
      .map((b) => b.tagName),
  ).toEqual(["B", "B", "B"]);
});

test("a keystroke in the field draws the palette, not its footer", () => {
  render(<Harness items={[item("one", "a")]} />);
  const before = drawn.keys;
  // The counter sees a draw at all.
  expect(before).toBeGreaterThan(0);
  type("o");
  expect(field()).toHaveProperty("value", "o");
  expect(drawn.keys - before).toBe(0);
});
