import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { Preview } from "@/bindings";
import { PreviewLine } from "@/features/generate/preview-line";
import { full } from "@/lib/config";
import { useConfig } from "@/stores/config";

const { seedPreview } = vi.hoisted(() => ({ seedPreview: vi.fn() }));

vi.mock("@/bindings", () => ({ commands: { seedPreview } }));

/** Each read answers with the next of `counts`, the last one after them. */
const reads = (...counts: Preview[]) => {
  let at = 0;
  seedPreview.mockImplementation(() =>
    Promise.resolve({
      status: "ok",
      data: counts[Math.min(at++, counts.length - 1)],
    }),
  );
};

const shown = async () => {
  useConfig.setPath("config", full({}));
  render(<PreviewLine />);
  await waitFor(() => expect(seedPreview).toHaveBeenCalled());
};

const edit = (settings: Record<string, boolean>) =>
  act(() => useConfig.setPath("config.settings", settings));

afterEach(() => {
  cleanup();
  seedPreview.mockReset();
});

test("the line counts the checks the settings deal", async () => {
  reads({ checks: 144, shuffled: 138, real: 54 });
  await shown();
  expect(screen.getByText(/144 checks/)).toBeTruthy();
  expect(screen.getByText("138 shuffled")).toBeTruthy();
  expect(screen.getByText(/54 with a real item/)).toBeTruthy();
});

test("a settings edit reads the counts again", async () => {
  reads(
    { checks: 144, shuffled: 138, real: 54 },
    { checks: 302, shuffled: 296, real: 91 },
  );
  await shown();
  const before = seedPreview.mock.calls.length;
  await edit({ chests: true });
  await waitFor(() =>
    expect(seedPreview.mock.calls.length).toBeGreaterThan(before),
  );
  expect(screen.getByText(/302 checks/)).toBeTruthy();
  expect(screen.getByText("296 shuffled")).toBeTruthy();
});

test("nothing shows while the counts are on their way, or when they fail", async () => {
  let done: (answer: unknown) => void = () => {};
  seedPreview.mockReturnValue(
    new Promise((resolve) => {
      done = resolve;
    }),
  );
  useConfig.setPath("config", full({}));
  render(<PreviewLine />);
  expect(screen.queryByText(/checks/)).toBeNull();
  await act(() => {
    done({ status: "error", error: "no dump" });
    return Promise.resolve();
  });
  expect(screen.queryByText(/checks/)).toBeNull();
});
