import { expect, test } from "vitest";
import { claimFoot, pageKey, useShell } from "@/stores/shell";
import { useUi } from "@/stores/ui";

test("an unsaved bar marks the page it shows on, until it goes", () => {
  useUi.setPath("tab", "Settings");
  useUi.setPath("section", "targets");
  const release = claimFoot();
  expect(useShell.getState().drafts?.[pageKey("Settings", "targets")]).toBe(1);
  expect(useShell.getState().unsaved).toBe(1);
  expect(useShell.getState().drafts?.[pageKey("Save", "targets")]).toBe(
    undefined,
  );
  release();
  expect(useShell.getState().drafts?.[pageKey("Settings", "targets")]).toBe(0);
  expect(useShell.getState().unsaved).toBe(0);
});

test("a tab page is keyed by its tab", () => {
  useUi.setPath("tab", "Save");
  const release = claimFoot();
  expect(useShell.getState().drafts?.[pageKey("Save", "")]).toBe(1);
  release();
});
