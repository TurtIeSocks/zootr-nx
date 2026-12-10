import { save } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ReportDialog } from "@/shell/report-dialog";
import { reportBug, useReport } from "@/stores/report";
import { useRoute } from "@/stores/route";

const reportSave = vi.fn((..._: unknown[]) =>
  Promise.resolve({ status: "ok", data: null }),
);
const reportName = vi.fn((run: string | null) =>
  Promise.resolve(`zootr-report-${run ?? "app"}-x.zip`),
);
vi.mock("@/bindings", () => ({
  commands: {
    reportName: (run: string | null) => reportName(run),
    reportSave: (...args: unknown[]) => reportSave(...args),
  },
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ save: vi.fn() }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
vi.mock("@tauri-apps/api/path", () => ({
  downloadDir: () => Promise.resolve("/dl"),
  join: (...parts: string[]) => Promise.resolve(parts.join("/")),
}));

beforeEach(() => {
  reportSave.mockClear();
  vi.mocked(openUrl).mockClear();
  vi.mocked(save).mockReset();
});
afterEach(() => {
  cleanup();
  useReport.setState({ open: false, note: "" });
  useRoute.setPath("run", null);
});

test("it lists what the report holds and shows what the app already saw", () => {
  reportBug("Check: Front left");
  render(<ReportDialog />);
  expect(screen.getByText(/The seed's spoiler/)).toBeTruthy();
  expect(screen.getByText("Check: Front left")).toBeTruthy();
  expect(
    (screen.getByLabelText("What happened") as HTMLTextAreaElement).value,
  ).toBe("");
});

test("Save Report saves the zip where asked, then opens the issue form", async () => {
  vi.mocked(save).mockResolvedValue("/dl/zootr-report-app-x.zip");
  reportBug("TypeError: spots is null");
  render(<ReportDialog />);
  fireEvent.change(screen.getByLabelText("What happened"), {
    target: { value: "It broke" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Save Report" }));
  await waitFor(() => expect(openUrl).toHaveBeenCalled());
  expect(vi.mocked(save).mock.calls[0]?.[0]?.defaultPath).toBe(
    "/dl/zootr-report-app-x.zip",
  );
  expect(reportSave).toHaveBeenCalledWith(
    "/dl/zootr-report-app-x.zip",
    expect.any(String),
    "TypeError: spots is null\n\nIt broke",
    null,
  );
  const q = new URL(vi.mocked(openUrl).mock.calls[0]?.[0] ?? "").searchParams;
  expect(q.get("template")).toBe("bug.yml");
  expect(q.get("details")).toBe("TypeError: spots is null");
  expect(q.get("what")).toBe("It broke");
  expect(useReport.getState().open).toBe(false);
});

test("in a run, the report packs that run", async () => {
  vi.mocked(save).mockResolvedValue("/dl/zootr-report-abcd1234-x.zip");
  useRoute.setPath("run", "abcd1234");
  reportBug();
  render(<ReportDialog />);
  expect(screen.getByText("This run's logs")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Save Report" }));
  await waitFor(() => expect(reportSave).toHaveBeenCalled());
  expect(reportName).toHaveBeenCalledWith("abcd1234");
  expect(reportSave.mock.calls[0]?.[3]).toBe("abcd1234");
});

test("cancelling the save dialog saves and opens nothing", async () => {
  vi.mocked(save).mockResolvedValue(null);
  reportBug("x");
  render(<ReportDialog />);
  fireEvent.click(screen.getByRole("button", { name: "Save Report" }));
  await waitFor(() => expect(save).toHaveBeenCalled());
  expect(reportSave).not.toHaveBeenCalled();
  expect(openUrl).not.toHaveBeenCalled();
  expect(useReport.getState().open).toBe(true);
});

test("Open Issue opens the form for the report's kind, saving nothing", async () => {
  reportBug("Black screen: FakeCastle", "seed");
  render(<ReportDialog />);
  fireEvent.change(screen.getByLabelText("What happened"), {
    target: { value: "Link couldn't leave the courtyard" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Open Issue" }));
  await waitFor(() => expect(openUrl).toHaveBeenCalled());
  expect(save).not.toHaveBeenCalled();
  expect(reportSave).not.toHaveBeenCalled();
  const q = new URL(vi.mocked(openUrl).mock.calls[0]?.[0] ?? "").searchParams;
  expect(q.get("template")).toBe("seed.yml");
  expect(q.get("rescue")).toBe("Black screen: FakeCastle");
  expect(q.get("what")).toBe("Link couldn't leave the courtyard");
  expect(useReport.getState().open).toBe(false);
});
