import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { ChangeList } from "@/components/change-list";
import { useConfig } from "@/stores/config";
import { toggleDef } from "@/test/fixtures";

afterEach(cleanup);

test("a change on a panel the app hides is listed under its name", () => {
  const def = toggleDef("Foe Shuffle", { group: "Foes", experimental: true });
  useConfig.setPath("schema", [def]);
  expect(useConfig.getState().groups).toEqual([]);
  render(<ChangeList changes={[{ def, before: "Off", after: "On" }]} />);
  expect(screen.getByText("Foes")).toBeTruthy();
  expect(screen.getByText("Foe Shuffle")).toBeTruthy();
});
