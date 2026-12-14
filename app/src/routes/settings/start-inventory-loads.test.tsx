import { cleanup, render } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { commands, type SettingDef } from "@/bindings";
import { full } from "@/lib/config";
import { StartInventory } from "@/routes/settings/start-inventory";
import { useConfig } from "@/stores/config";
import { toggleDef } from "@/test/fixtures";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const inventory: SettingDef = {
  ...toggleDef("start-inventory", { group: "Inventory", label: "Starting" }),
  kind: { type: "inventory", default: {} },
};

test("the grid and the arsenal behind All are asked for at the same moment", () => {
  const items = vi
    .spyOn(commands, "startItems")
    .mockReturnValue(new Promise(() => {}));
  const arsenal = vi
    .spyOn(commands, "startArsenal")
    .mockReturnValue(new Promise(() => {}));
  useConfig.setPath("schema", [inventory]);
  useConfig.setPath("config", full({}));
  render(<StartInventory def={inventory} />);
  expect(items).toHaveBeenCalledTimes(1);
  expect(arsenal).toHaveBeenCalledTimes(1);
});
