import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { commands, type RunRow } from "@/bindings";
import { ChangeSeedDialog } from "@/features/runs/change-seed-dialog";
import { forgetProgress } from "@/features/runs/progress";
import { useConfig } from "@/stores/config";
import { useSeeds } from "@/stores/seeds";
import { useShell } from "@/stores/shell";
import { runRow, summary } from "@/test/fixtures";

/** How often the dialog's frame drew: it draws with the dialog's own
 * component, which a seed being made elsewhere must leave alone. */
const drawn = vi.hoisted(() => ({ frames: 0 }));
vi.mock("@/components/dialogs", async (original) => {
  const real = await original<typeof import("@/components/dialogs")>();
  return {
    ...real,
    BasicDialog: (props: React.ComponentProps<typeof real.BasicDialog>) => {
      drawn.frames++;
      return real.BasicDialog(props);
    },
  };
});

beforeEach(() => {
  mockIPC(() => {});
  useShell.setState({}, true);
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  clearMocks();
  forgetProgress();
  useSeeds.setPath("status", { game: false, targets: [] });
});

const onClose = vi.fn();

/** A run with a seed: started 3 h 12 m ago in play, or only generated. */
const row = (state: "started" | "ready"): RunRow =>
  runRow(
    { seed: "4", started: state === "started" ? 1 : null },
    { state, seed: summary({ id: 4 }) },
  );

function show(r: RunRow) {
  vi.spyOn(commands, "runProgress").mockResolvedValue({
    status: "ok",
    data: { found: 214, total: 1709, rewards: 3, songs: 6, played: 11_520 },
  });
  vi.spyOn(commands, "runs").mockResolvedValue({ status: "ok", data: [] });
  useConfig.setPath("schema", []);
  render(<ChangeSeedDialog row={r} open onClose={onClose} />);
}

const spyReroll = () =>
  vi
    .spyOn(commands, "runReroll")
    .mockResolvedValue({ status: "error", error: "FakeStop" });
const change = () => screen.getByRole("button", { name: "Change seed" });

test("a started run is warned first that the save is wiped, with its play time", async () => {
  show(row("started"));
  expect(
    screen.getByText(
      /This wipes the save\. A snapshot is kept and you can restore it/,
    ),
  ).toBeTruthy();
  expect(await screen.findByText(/3 h 12 m/)).toBeTruthy();
});

test("an unstarted run isn't warned, and has no save to wipe", () => {
  show(row("ready"));
  expect(screen.queryByText(/This wipes the save/)).toBeNull();
});

test("a new random seed is the default, and asks for no seed", async () => {
  const reroll = spyReroll();
  show(row("ready"));
  expect(
    screen
      .getByRole("radio", { name: /A new random seed/ })
      .getAttribute("aria-checked"),
  ).toBe("true");
  fireEvent.click(change());
  await waitFor(() =>
    expect(reroll).toHaveBeenCalledWith("fake-run", null, expect.anything()),
  );
  expect(onClose).toHaveBeenCalled();
});

test("a seed number is sent as typed, on a started run too", async () => {
  const reroll = spyReroll();
  show(row("started"));
  fireEvent.click(screen.getByRole("radio", { name: /share string or seed/ }));
  expect((change() as HTMLButtonElement).disabled).toBe(true);
  fireEvent.change(screen.getByRole("textbox", { name: /Share string/ }), {
    target: { value: " 8675309 " },
  });
  fireEvent.click(change());
  await waitFor(() =>
    expect(reroll).toHaveBeenCalledWith(
      "fake-run",
      "8675309",
      expect.anything(),
    ),
  );
});

test("a share string shows what it holds and is sent whole", async () => {
  const reroll = spyReroll();
  vi.spyOn(commands, "shareSettings").mockResolvedValue({
    status: "ok",
    data: { seed: "31", settings: {}, pins: 0, test: {} as never },
  });
  show(row("ready"));
  fireEvent.click(screen.getByRole("radio", { name: /share string or seed/ }));
  fireEvent.change(screen.getByRole("textbox", { name: /Share string/ }), {
    target: { value: "ZR2-FAKE" },
  });
  expect(await screen.findByText(/Seed 31/)).toBeTruthy();
  fireEvent.click(change());
  await waitFor(() =>
    expect(reroll).toHaveBeenCalledWith(
      "fake-run",
      "ZR2-FAKE",
      expect.anything(),
    ),
  );
});

test("a share string is read once, and the button waits for that read", async () => {
  spyReroll();
  let answer: (v: unknown) => void = () => {};
  const read = vi.spyOn(commands, "shareSettings").mockImplementation(
    () =>
      new Promise((resolve) => {
        answer = resolve as (v: unknown) => void;
      }),
  );
  show(row("ready"));
  fireEvent.click(screen.getByRole("radio", { name: /share string or seed/ }));
  fireEvent.change(screen.getByRole("textbox", { name: /Share string/ }), {
    target: { value: "ZR2-FAKE" },
  });
  expect((change() as HTMLButtonElement).disabled).toBe(true);
  act(() =>
    answer({
      status: "ok",
      data: { seed: "31", settings: {}, pins: 0, test: {} as never },
    }),
  );
  expect(await screen.findByText(/Seed 31/)).toBeTruthy();
  expect((change() as HTMLButtonElement).disabled).toBe(false);
  expect(read).toHaveBeenCalledTimes(1);
});

test("it waits while the run's game runs, and says to close it", () => {
  act(() =>
    useSeeds.setPath("status", {
      game: false,
      targets: [
        { name: "FakeTarget", running: true, run: "fake-run" } as never,
      ],
    }),
  );
  show(row("started"));
  expect((change() as HTMLButtonElement).disabled).toBe(true);
  expect(screen.getByText(/Close the game first/)).toBeTruthy();
});

test("a seed being made turns the button off without drawing the dialog around it", () => {
  show(row("ready"));
  const before = drawn.frames;
  // The counter sees a draw at all.
  expect(before).toBeGreaterThan(0);
  expect((change() as HTMLButtonElement).disabled).toBe(false);
  act(() => useSeeds.setPath("busy", true));
  expect((change() as HTMLButtonElement).disabled).toBe(true);
  expect(drawn.frames - before).toBe(0);
  act(() => useSeeds.setPath("busy", false));
});

test("a share string with a dot shows the backend's error, and the one without it still reads", async () => {
  spyReroll();
  const read = vi
    .spyOn(commands, "shareSettings")
    .mockImplementation(async (code) =>
      code.endsWith(".")
        ? { status: "error", error: "FakeCut" }
        : {
            status: "ok",
            data: { seed: "31", settings: {}, pins: 0, test: {} as never },
          },
    );
  show(row("ready"));
  fireEvent.click(screen.getByRole("radio", { name: /share string or seed/ }));
  const box = screen.getByRole("textbox", { name: /Share string/ });
  fireEvent.change(box, { target: { value: "ZR2-FAKE." } });
  expect(await screen.findByText("FakeCut")).toBeTruthy();
  fireEvent.change(box, { target: { value: "ZR2-FAKE" } });
  expect(await screen.findByText(/Seed 31/)).toBeTruthy();
  expect((change() as HTMLButtonElement).disabled).toBe(false);
  expect(read).toHaveBeenCalledTimes(2);
});

test("a read that throws can be tried again by typing the string again", async () => {
  spyReroll();
  const read = vi
    .spyOn(commands, "shareSettings")
    .mockRejectedValueOnce(new Error("FakeDown"))
    .mockResolvedValue({
      status: "ok",
      data: { seed: "31", settings: {}, pins: 0, test: {} as never },
    });
  show(row("ready"));
  fireEvent.click(screen.getByRole("radio", { name: /share string or seed/ }));
  const box = screen.getByRole("textbox", { name: /Share string/ });
  fireEvent.change(box, { target: { value: "ZR2-FAKE" } });
  expect(await screen.findByText(/FakeDown/)).toBeTruthy();
  fireEvent.change(box, { target: { value: "ZR2-FAKE " } });
  expect(await screen.findByText(/Seed 31/)).toBeTruthy();
  expect(read).toHaveBeenCalledTimes(2);
});

test("each opening starts empty, on a new random seed", () => {
  spyReroll();
  const r = row("ready");
  const first = render(<ChangeSeedDialog row={r} open onClose={onClose} />);
  useConfig.setPath("schema", []);
  fireEvent.click(screen.getByRole("radio", { name: /share string or seed/ }));
  fireEvent.change(screen.getByRole("textbox", { name: /Share string/ }), {
    target: { value: "77" },
  });
  first.rerender(<ChangeSeedDialog row={r} open={false} onClose={onClose} />);
  first.rerender(<ChangeSeedDialog row={r} open onClose={onClose} />);
  expect(
    screen
      .getByRole("radio", { name: /A new random seed/ })
      .getAttribute("aria-checked"),
  ).toBe("true");
  fireEvent.click(screen.getByRole("radio", { name: /share string or seed/ }));
  expect(
    (screen.getByRole("textbox", { name: /Share string/ }) as HTMLInputElement)
      .value,
  ).toBe("");
});
