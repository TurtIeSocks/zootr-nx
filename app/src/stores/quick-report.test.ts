import { expect, test, vi } from "vitest";
import { events, type QuickReport } from "@/bindings";
import { beeps } from "@/lib/beeps";
import { toasts } from "@/lib/toast";
import { init } from "@/stores/quick-report";

vi.mock("@/lib/beeps", () => ({ beeps: vi.fn() }));

test("a quick report beeps and toasts how it went", async () => {
  let tell = (_: QuickReport) => {};
  vi.spyOn(events.quickReport, "listen").mockImplementation(async (hear) => {
    tell = (payload) => hear({ event: "quick-report", id: 0, payload });
    return () => {};
  });
  await init();
  tell({ folder: "/fake/reports/one", error: null });
  expect(beeps).toHaveBeenLastCalledWith(true);
  expect(toasts()[0]).toMatchObject({
    kind: "success",
    text: "Quick report saved",
  });
  tell({ folder: null, error: "the disk is full" });
  expect(beeps).toHaveBeenLastCalledWith(false);
  expect(toasts()[0]).toMatchObject({ kind: "error" });
  expect(toasts()[0]?.text).toContain("the disk is full");
});
