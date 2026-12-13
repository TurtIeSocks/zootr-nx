import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { HistoryRescue } from "@/shell/history-rescue";
import { useUpdate } from "@/stores/update";

const setAside = vi.fn(async () => ({
  status: "ok",
  data: "/h/history-set-aside-7",
}));
const reveal = vi.fn(async () => ({ status: "ok", data: null }));
const history = vi.fn(async () => ({
  status: "ok",
  data: { installed: null, entries: [], ap_refresh: false },
}));

vi.mock("@/bindings", () => ({
  commands: {
    historySetAside: () => setAside(),
    revealHistory: () => reveal(),
    history: () => history(),
    status: async () => ({ status: "ok", data: { game: true, targets: [] } }),
  },
}));

vi.mock("@/features/update/install", () => ({
  installable: async () => null,
  install: async () => {},
}));

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  useUpdate.setPath("latest", null);
});

const ERROR = "reading index.json: unknown variant `FakeMark`";

test("it says why the history didn't load", () => {
  render(<HistoryRescue error={ERROR} />);
  expect(screen.getByText(ERROR, { exact: false })).toBeTruthy();
  expect(screen.getByText("Get the latest release")).toBeTruthy();
});

test("it offers the newer release when one is out", () => {
  useUpdate.setPath("latest", {
    version: "9.0.0",
    url: "https://example.com/release",
    changelog: "https://example.com/changelog",
    notes: "",
    published: "",
    apCompat: null,
  });
  render(<HistoryRescue error={ERROR} />);
  expect(screen.getByText("zootr-nx v9.0.0")).toBeTruthy();
  expect(screen.queryByText("Skip This Version")).toBeNull();
});

test("Show Folder reveals the history", () => {
  render(<HistoryRescue error={ERROR} />);
  fireEvent.click(screen.getByRole("button", { name: /Show Folder/ }));
  expect(reveal).toHaveBeenCalledOnce();
});

test("setting aside asks twice, then moves it and reads the history again", async () => {
  render(<HistoryRescue error={ERROR} />);
  const button = screen.getByRole("button", { name: /Set Aside/ });
  fireEvent.click(button);
  expect(setAside).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: /Really set it aside/ }));
  await waitFor(() => expect(history).toHaveBeenCalled());
  expect(setAside).toHaveBeenCalledOnce();
});
