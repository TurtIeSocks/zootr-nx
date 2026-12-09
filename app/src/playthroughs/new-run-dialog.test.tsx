import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { commands, type RunRow } from "@/bindings";
import { NewRunDialog } from "@/playthroughs/new-run-dialog";
import { useConfig } from "@/stores/config";
import { ROUTE, useRoute } from "@/stores/route";
import { useRuns } from "@/stores/runs";
import { runRow } from "@/test/fixtures";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const onClose = vi.fn();

function show(rows: RunRow[], picked: string | null = null) {
  useConfig.setPath("config.targets", [
    { name: "Emu", app: "/a", mod_dir: "/m" },
    { name: "Native", app: "/b", mod_dir: "/n" },
  ]);
  useConfig.setPath("config.picked", picked);
  useRuns.setState({ rows, loaded: true });
  render(<NewRunDialog open onClose={onClose} />);
}

const field = (name: string) => screen.getByRole("textbox", { name });

/** Makes `runCreate` answer with a run called `FakeMade`. */
function spyCreate() {
  const made = runRow({ id: "made-id", name: "FakeMade" }).run;
  vi.spyOn(commands, "runs").mockResolvedValue({ status: "ok", data: [] });
  return vi
    .spyOn(commands, "runCreate")
    .mockResolvedValue({ status: "ok", data: made });
}

test("the target field lists the picked target first", () => {
  show([], "Native");
  const options = within(screen.getByRole("combobox", { name: "Target" }))
    .getAllByRole("option")
    .map((o) => o.textContent);
  expect(options).toEqual(["Native", "Emu"]);
});

test("Standard or Archipelago is hidden while there are no runs", () => {
  show([]);
  expect(screen.queryByRole("group", { name: "Kind" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Archipelago" })).toBeNull();
});

test("with a run, Standard is picked, and Archipelago asks for the slot's file", () => {
  show([runRow()]);
  const standard = screen.getByRole("button", { name: "Standard" });
  expect(standard.getAttribute("aria-pressed")).toBe("true");
  expect(screen.queryByText("Slot File")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Archipelago" }));
  expect(screen.getByText("Slot File")).toBeTruthy();
  expect(
    (screen.getByRole("button", { name: "Create" }) as HTMLButtonElement)
      .disabled,
  ).toBe(true);
});

test("Create makes the run and opens its Play page", async () => {
  const create = spyCreate();
  useRoute.setState({ ...ROUTE, tab: "Settings", section: "Shuffles" });
  show([], "Native");
  fireEvent.change(field("Name"), { target: { value: " Gauntlet " } });
  fireEvent.change(field("Description"), { target: { value: "Tuesday" } });
  fireEvent.click(screen.getByRole("button", { name: "Create" }));
  await waitFor(() =>
    expect(create).toHaveBeenCalledWith("Native", "Gauntlet", "Tuesday", {
      type: "standard",
    }),
  );
  await waitFor(() =>
    expect(useRoute.getState()).toMatchObject({ tab: "Play", run: "made-id" }),
  );
  expect(onClose).toHaveBeenCalled();
});

test("a blank name shows the next one as its placeholder and goes blank", async () => {
  const create = spyCreate();
  show([runRow({ name: "Run 1" })]);
  expect(field("Name").getAttribute("placeholder")).toBe("Run 2");
  fireEvent.click(screen.getByRole("button", { name: "Create" }));
  await waitFor(() =>
    expect(create).toHaveBeenCalledWith("Emu", "", "", { type: "standard" }),
  );
});

test("an Archipelago run goes with its file", async () => {
  const create = spyCreate();
  show([runRow()]);
  fireEvent.click(screen.getByRole("button", { name: "Archipelago" }));
  fireEvent.change(screen.getByLabelText("Slot File"), {
    target: { value: "/seeds/AP_1_P1_Link.apznx" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Create" }));
  await waitFor(() =>
    expect(create).toHaveBeenCalledWith("Emu", "", "", {
      type: "ap",
      file: "/seeds/AP_1_P1_Link.apznx",
    }),
  );
});

test("why a run couldn't be made shows in the dialog", async () => {
  vi.spyOn(commands, "runCreate").mockResolvedValue({
    status: "error",
    error: "No such target",
  });
  show([]);
  fireEvent.click(screen.getByRole("button", { name: "Create" }));
  expect(await screen.findByText(/No such target/)).toBeTruthy();
  expect(onClose).not.toHaveBeenCalled();
});
