import { expect, test, vi } from "vitest";
import { reportUrl } from "@/checks/report";

vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));

test("a note fills the issue form's fields", () => {
  const { url, copy } = reportUrl(
    "Check: Front left\nIt broke",
    "Checks",
    "1.2",
  );
  const q = new URL(url).searchParams;
  expect(q.get("template")).toBe("bug.yml");
  expect(q.get("title")).toBe("Check: Front left");
  expect(q.get("what")).toBe("Check: Front left\nIt broke");
  expect(q.get("version")).toBe("1.2");
  expect(q.get("page")).toBe("Checks");
  expect(copy).toBeUndefined();
});

test("a note too long for a link goes to the clipboard instead", () => {
  const note = "x".repeat(9000);
  const { url, copy } = reportUrl(note, "Play", "1.2");
  expect(url.length).toBeLessThan(7500);
  expect(copy).toBe(note);
  expect(new URL(url).searchParams.get("what")).toContain("paste");
});

test("a blank note still has a title", () => {
  expect(
    new URL(reportUrl("", "Play", "1").url).searchParams.get("title"),
  ).toBe("Bug report");
});
