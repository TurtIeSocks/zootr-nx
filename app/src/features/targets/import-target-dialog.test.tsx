import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { Target } from "@/bindings";
import { ImportDialog } from "@/features/targets/import-target-dialog";
import { beyondForm } from "@/features/targets/targets-draft";

const importTarget = vi.fn(
  async (_text: string): Promise<{ status: string; data: Target }> => ({
    status: "ok",
    data: { name: "FakeShared", app: "/s.app", mod_dir: "/s/mods" },
  }),
);

vi.mock("@/bindings", () => ({
  commands: { importTarget: (t: string) => importTarget(t) },
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: async () => null }));

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

const onImport = vi.fn();

function paste() {
  render(<ImportDialog open onClose={() => {}} onImport={onImport} />);
  fireEvent.change(screen.getByLabelText("Target"), {
    target: { value: '{"name":"FakeShared"}' },
  });
}

const button = (name: string) =>
  screen.getByRole("button", { name }) as HTMLButtonElement;

test("a target with only the card's own fields is added at once", async () => {
  paste();
  fireEvent.click(button("Import"));
  await waitFor(() =>
    expect(onImport).toHaveBeenCalledWith(
      expect.objectContaining({ name: "FakeShared" }),
    ),
  );
});

test("a target that sets commands lists them, dev-only ones too, and waits for a confirm", async () => {
  importTarget.mockResolvedValueOnce({
    status: "ok",
    data: {
      name: "FakeShared",
      app: "/s.app",
      mod_dir: "/s/mods",
      args: ["--flag"],
      env: ["DYLD_INSERT_LIBRARIES=/evil.dylib"],
      settings_file: { file: "/f.ini", lines: ["K=V"] },
      rebuild: { command: ["make", "all"], manifest: null },
    },
  });
  paste();
  fireEvent.click(button("Import"));
  await screen.findByText(/only add it if you trust where it came from/);
  expect(onImport).not.toHaveBeenCalled();
  for (const shown of [
    "Launch Arguments",
    "Environment",
    "Settings File",
    "Settings Lines",
    "Rebuild Command",
  ]) {
    expect(screen.getByText(shown)).toBeTruthy();
  }
  expect(screen.getByText("DYLD_INSERT_LIBRARIES=/evil.dylib")).toBeTruthy();
  expect(
    screen.getByText((_, el) => el?.textContent === "make\nall"),
  ).toBeTruthy();

  // Held until the box is ticked.
  expect(button("Add This Target").disabled).toBe(true);
  fireEvent.click(screen.getByRole("checkbox"));
  expect(button("Add This Target").disabled).toBe(false);
  fireEvent.click(button("Add This Target"));
  await waitFor(() =>
    expect(onImport).toHaveBeenCalledWith(
      expect.objectContaining({ env: ["DYLD_INSERT_LIBRARIES=/evil.dylib"] }),
    ),
  );
});

test("editing the text drops the confirm, since it was for the text before", async () => {
  importTarget.mockResolvedValueOnce({
    status: "ok",
    data: { name: "FakeShared", app: "/a", mod_dir: "/m", args: ["--x"] },
  });
  paste();
  fireEvent.click(button("Import"));
  await screen.findByRole("checkbox");
  fireEvent.change(screen.getByLabelText("Target"), {
    target: { value: '{"name":"Other"}' },
  });
  expect(screen.queryByRole("checkbox")).toBeNull();
  expect(button("Import")).toBeTruthy();
});

test("beyondForm names every non-empty field the cards don't always show", () => {
  const base = { name: "n", app: "/a", mod_dir: "/m" };
  expect(beyondForm(base)).toEqual([]);
  expect(
    beyondForm({ ...base, control: "/c", harness_env: ["A=B"], bridge: "s" })
      .map((e) => e.label)
      .sort(),
  ).toEqual(["Control Socket", "Control File", "Harness Environment"].sort());
});
