import { expect, test } from "vitest";
import { useRoute } from "@/stores/route";
import { claimFoot, go, openSettings, pageKey, useShell } from "@/stores/shell";

test("an unsaved bar marks the page it shows on, until it goes", () => {
  useRoute.setPath("tab", "Settings");
  useRoute.setPath("section", "targets");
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
  useRoute.setPath("tab", "Save");
  const release = claimFoot();
  expect(useShell.getState().drafts?.[pageKey("Save", "")]).toBe(1);
  release();
});

test("go and openSettings stay in the open run unless told otherwise", () => {
  useRoute.setState({ tab: "Play", section: "settings", run: "ganon" });
  go({ tab: "Map" });
  expect(useRoute.getState()).toMatchObject({ tab: "Map", run: "ganon" });
  openSettings("targets");
  expect(useRoute.getState()).toMatchObject({
    tab: "Settings",
    section: "targets",
    run: "ganon",
  });
  go({ tab: "Play", run: "link" });
  expect(useRoute.getState().run).toBe("link");
  go({ section: "targets", run: null });
  expect(useRoute.getState()).toMatchObject({ tab: "Settings", run: null });
});
