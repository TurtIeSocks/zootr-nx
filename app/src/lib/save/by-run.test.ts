import { afterEach, expect, test } from "vitest";
import { switchSave } from "@/lib/save/by-run";
import { SAVE_UI } from "@/lib/save/state";
import { useUi } from "@/stores/ui";

afterEach(() => useUi.setPath("save", SAVE_UI));

const edit = (value: string) => ({ hash: 9, index: 0, value });

/** Stages `value` on slot `slot` of the run open now. */
function stage(slot: number, value: string) {
  useUi.setPath("save.slot", slot);
  useUi.setPath("save.edits", [edit(value)]);
  useUi.setPath("save.changes", 1);
}

test("each run keeps its own pending edits, neither carried nor lost", () => {
  switchSave("run-a");
  stage(2, "18");
  switchSave("run-b");
  expect(useUi.getPath("save.edits")).toEqual([]);
  expect(useUi.getPath("save.slot")).toBeNull();
  stage(0, "4");
  switchSave("run-a");
  expect(useUi.getPath("save.edits")).toEqual([edit("18")]);
  expect(useUi.getPath("save.slot")).toBe(2);
  expect(useUi.getPath("save.changes")).toBe(1);
  switchSave(null);
  expect(useUi.getPath("save.edits")).toEqual([]);
  switchSave("run-b");
  expect(useUi.getPath("save.edits")).toEqual([edit("4")]);
  expect(Object.keys(useUi.getPath("save.held")).sort()).toEqual(["", "run-a"]);
});

test("the page's tab and Flags query stay as they are across runs", () => {
  useUi.setPath("save.tab", "flags");
  switchSave("run-a");
  expect(useUi.getPath("save.tab")).toBe("flags");
  expect(useUi.getPath("save.run")).toBe("run-a");
});
