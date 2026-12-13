import type { Update } from "@tauri-apps/plugin-updater";
import {
  act,
  cleanup,
  fireEvent,
  render,
  renderHook,
  screen,
} from "@testing-library/react";
import { StrictMode } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { install, installable, type Progress } from "@/features/update/install";
import { ReleaseCard } from "@/features/update/release-card";
import { UpdateAlert } from "@/features/update/update-alert";
import { restart, useRestart } from "@/features/update/use-install";
import { toast, toasts } from "@/lib/toast";
import { useUpdate } from "@/stores/update";

vi.mock("@/features/update/install", () => ({
  installable: vi.fn(),
  install: vi.fn(),
}));

/** How often the card's own frame drew: its Release Page link sits in the
 * card's root, so it draws only with the card. */
const drawn = vi.hoisted(() => ({ card: 0 }));
vi.mock("@/features/update/release-link", async (original) => {
  const real =
    await original<typeof import("@/features/update/release-link")>();
  return {
    ...real,
    ReleaseLink: (props: Parameters<typeof real.ReleaseLink>[0]) => {
      if (props.children === "Release Page") drawn.card++;
      return real.ReleaseLink(props);
    },
  };
});

const UPDATE = { version: "0.2.0" } as Update;

const RELEASE = {
  version: "0.2.0",
  url: "https://github.com/o/r/releases/tag/v0.2.0",
  changelog: "https://github.com/o/r/blob/main/CHANGELOG.md",
  notes: "",
  published: "",
  apCompat: null,
};

beforeEach(() => {
  useUpdate.setState({
    latest: RELEASE,
    current: "0.1.0",
    commit: "",
    release: true,
  });
  vi.mocked(installable).mockResolvedValue(UPDATE);
});

afterEach(() => {
  cleanup();
  useUpdate.setState({
    offered: null,
    installable: null,
    progress: null,
    error: null,
  });
  vi.clearAllMocks();
  for (const t of toasts()) toast.dismiss(t.id);
});

/** The progress callback of the install in flight. */
const ticker = () => {
  let tick: (p: Progress) => void = () => {};
  vi.mocked(install).mockImplementation((_, on) => {
    tick = on;
    return new Promise(() => {});
  });
  return (p: Progress) => act(() => tick(p));
};

test("an install started from the card shows its progress in the card", async () => {
  const tick = ticker();
  render(<ReleaseCard release={RELEASE} />);
  await act(async () => {});
  fireEvent.click(screen.getByRole("button", { name: "Install & Restart" }));
  tick({ done: 25, total: 100 });
  expect(screen.getByRole("progressbar").getAttribute("aria-valuenow")).toBe(
    "25",
  );
  expect(screen.getByRole("button", { name: "Installing…" })).toBeTruthy();
});

test("the line's Restart and the card's install show the same progress", async () => {
  const tick = ticker();
  render(<UpdateAlert />);
  await act(async () => {});
  fireEvent.click(screen.getByRole("button", { name: "v0.2.0 is ready" }));
  await act(async () => {});
  fireEvent.click(screen.getByRole("button", { name: "Install & Restart" }));
  tick({ done: 40, total: 100 });
  expect(screen.getAllByRole("button", { name: "Installing…" })).toHaveLength(
    2,
  );
  expect(install).toHaveBeenCalledTimes(1);
});

test("the updater is asked once per version, however many places show it", async () => {
  render(<UpdateAlert />);
  renderHook(() => useRestart("0.2.0"));
  await act(async () => {});
  fireEvent.click(screen.getByRole("button", { name: "v0.2.0 is ready" }));
  await act(async () => {});
  expect(installable).toHaveBeenCalledTimes(1);
});

test("a failure in the card shows inline and does not toast", async () => {
  vi.mocked(install).mockRejectedValue("signature mismatch");
  render(<ReleaseCard release={RELEASE} />);
  await act(async () => {});
  await act(async () =>
    fireEvent.click(screen.getByRole("button", { name: "Install & Restart" })),
  );
  expect(screen.getByText(/The update didn't install/)).toBeTruthy();
  expect(toasts()).toEqual([]);
});

test("a failed Restart toasts once with two Restarts mounted", async () => {
  vi.mocked(install).mockRejectedValue("signature mismatch");
  const line = renderHook(() => useRestart("0.2.0"));
  renderHook(() => useRestart("0.2.0"));
  await act(async () => {});
  await act(async () => line.result.current());
  expect(toasts().map((t) => t.text)).toEqual([
    expect.stringContaining("The update didn't install"),
  ]);
});

test("a progress tick redraws the status line and not the card's frame", async () => {
  const tick = ticker();
  render(<ReleaseCard release={RELEASE} />);
  await act(async () => {});
  fireEvent.click(screen.getByRole("button", { name: "Install & Restart" }));
  tick({ done: 10, total: 100 });
  const before = drawn.card;
  // The counter sees a draw at all.
  expect(before).toBeGreaterThan(0);
  tick({ done: 60, total: 100 });
  expect(screen.getByRole("progressbar").getAttribute("aria-valuenow")).toBe(
    "60",
  );
  expect(drawn.card).toBe(before);
});

test("strict mode asks the updater once, and a failed install frees the button", async () => {
  let fail: (e: string) => void = () => {};
  vi.mocked(install).mockImplementation(
    () =>
      new Promise((_, reject) => {
        fail = reject;
      }),
  );
  render(
    <StrictMode>
      <UpdateAlert />
    </StrictMode>,
  );
  await act(async () => {});
  expect(installable).toHaveBeenCalledTimes(1);
  fireEvent.click(screen.getByRole("button", { name: "Restart" }));
  expect(screen.getByRole("button", { name: "Installing…" })).toBeTruthy();
  await act(async () => fail("signature mismatch"));
  expect(screen.getByRole("button", { name: "Restart" })).toBeTruthy();
});

test("a failure after the card closed toasts and isn't there when it opens again", async () => {
  let fail: (e: string) => void = () => {};
  vi.mocked(install).mockImplementation(
    () =>
      new Promise((_, reject) => {
        fail = reject;
      }),
  );
  const first = render(<ReleaseCard release={RELEASE} />);
  const keep = renderHook(() => useRestart("0.2.0"));
  await act(async () => {});
  fireEvent.click(screen.getByRole("button", { name: "Install & Restart" }));
  first.unmount();
  await act(async () => fail("signature mismatch"));
  expect(toasts().map((t) => t.text)).toEqual([
    expect.stringContaining("The update didn't install"),
  ]);
  render(<ReleaseCard release={RELEASE} />);
  await act(async () => {});
  expect(screen.queryByText(/The update didn't install/)).toBeNull();
  keep.unmount();
});

test("a card that opens never shows a failure from before it opened", async () => {
  useUpdate.setState({ error: "old failure" });
  render(<ReleaseCard release={RELEASE} />);
  await act(async () => {});
  expect(screen.queryByText(/The update didn't install/)).toBeNull();
});

test("a running install outlives the places that show it, and a click starts no second", async () => {
  vi.mocked(install).mockReturnValue(new Promise(() => {}));
  const first = render(<UpdateAlert />);
  await act(async () => {});
  fireEvent.click(screen.getByRole("button", { name: "Restart" }));
  first.unmount();
  await act(async () => {});
  render(<UpdateAlert />);
  await act(async () => {});
  const button = screen.getByRole("button", { name: "Installing…" });
  fireEvent.click(button);
  expect(install).toHaveBeenCalledTimes(1);
  expect(installable).toHaveBeenCalledTimes(1);
});

test("a second click in another place while an install runs starts no second", async () => {
  vi.mocked(install).mockReturnValue(new Promise(() => {}));
  render(<UpdateAlert />);
  await act(async () => {});
  fireEvent.click(screen.getByRole("button", { name: "v0.2.0 is ready" }));
  await act(async () => {});
  fireEvent.click(screen.getByRole("button", { name: "Restart" }));
  for (const b of screen.getAllByRole("button", { name: "Installing…" }))
    fireEvent.click(b);
  await act(async () => restart());
  expect(install).toHaveBeenCalledTimes(1);
});

test("an answer of none is asked again by the next place that shows the offer", async () => {
  vi.mocked(installable).mockResolvedValueOnce(null);
  const first = render(<UpdateAlert />);
  await act(async () => {});
  expect(screen.queryByRole("button", { name: "Restart" })).toBeNull();
  first.unmount();
  render(<UpdateAlert />);
  await act(async () => {});
  expect(installable).toHaveBeenCalledTimes(2);
  expect(screen.getByRole("button", { name: "Restart" })).toBeTruthy();
});
