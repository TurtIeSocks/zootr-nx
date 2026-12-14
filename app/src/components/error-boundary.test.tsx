import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ErrorBoundary } from "@/components/error-boundary";
import { useReport } from "@/stores/report";

const appLogWrite = vi.fn((..._: unknown[]) => Promise.resolve());
vi.mock("@/bindings", () => ({
  commands: { appLogWrite: (...args: unknown[]) => appLogWrite(...args) },
}));

let broken = true;

// biome-ignore lint/style/useComponentExportOnlyModules: a test file never hot reloads
function Fragile() {
  if (broken) throw new Error("spots is null");

  return <p>Fine now</p>;
}

beforeEach(() => {
  broken = true;
  // React reports caught errors too; keep the output readable.
  vi.spyOn(console, "error").mockImplementation(() => {});
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("a crash is written to the app log", () => {
  render(
    <ErrorBoundary label="Spoiler">
      <Fragile />
    </ErrorBoundary>,
  );
  expect(appLogWrite).toHaveBeenCalledWith(
    "error",
    "Spoiler hit a problem: spots is null",
    null,
  );
});

test("a view that throws shows what broke instead of a blank window", () => {
  render(
    <ErrorBoundary label="Spoiler">
      <Fragile />
    </ErrorBoundary>,
  );
  const alert = screen.getByRole("alert");
  expect(alert.textContent).toContain("Spoiler hit a problem");
  expect(alert.textContent).toContain("spots is null");
});

test("Try Again draws the view again", () => {
  render(
    <ErrorBoundary label="Spoiler">
      <Fragile />
    </ErrorBoundary>,
  );
  broken = false;
  fireEvent.click(screen.getByRole("button", { name: "Try Again" }));
  expect(screen.getByText("Fine now")).toBeTruthy();
});

test("moving to another view clears the problem", () => {
  const { rerender } = render(
    <ErrorBoundary label="Checks" resetKey="Checks">
      <Fragile />
    </ErrorBoundary>,
  );
  expect(screen.getByRole("alert")).toBeTruthy();
  broken = false;
  rerender(
    <ErrorBoundary label="Items" resetKey="Items">
      <Fragile />
    </ErrorBoundary>,
  );
  expect(screen.getByText("Fine now")).toBeTruthy();
});

test("Copy Details puts the error on the clipboard", async () => {
  const writeText = vi.fn(() => Promise.resolve());
  Object.assign(navigator, { clipboard: { writeText } });
  render(
    <ErrorBoundary label="Spoiler">
      <Fragile />
    </ErrorBoundary>,
  );
  fireEvent.click(screen.getByRole("button", { name: "Copy Details" }));
  expect(writeText).toHaveBeenCalledWith(
    expect.stringContaining("Spoiler: Error: spots is null"),
  );
  expect(await screen.findByRole("button", { name: "Copied" })).toBeTruthy();
});

test("Copy Details with no clipboard to write to stays put", async () => {
  const writeText = vi.fn(() => Promise.reject(new Error("denied")));
  Object.assign(navigator, { clipboard: { writeText } });
  render(
    <ErrorBoundary label="Spoiler">
      <Fragile />
    </ErrorBoundary>,
  );
  fireEvent.click(screen.getByRole("button", { name: "Copy Details" }));
  await waitFor(() => expect(writeText).toHaveBeenCalled());
  expect(screen.getByRole("button", { name: "Copy Details" })).toBeTruthy();
});

test("a crash's Report a bug opens the dialog with its details", () => {
  useReport.setState({ open: false, note: "" });
  render(
    <ErrorBoundary label="Spoiler">
      <Fragile />
    </ErrorBoundary>,
  );
  fireEvent.click(screen.getByRole("button", { name: "Report a bug" }));
  const { open, known } = useReport.getState();
  expect(open).toBe(true);
  expect(known).toContain("Spoiler: Error: spots is null");
});
