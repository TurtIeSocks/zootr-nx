import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test } from "vitest";
import { TooltipProvider } from "@/components/ui/tooltip";
import { DebugMenu } from "@/features/map-view/debug-menu";
import { MapLayers } from "@/features/map-view/map-layers";
import { RULE_LOOKS } from "@/features/map-view/rule-looks";
import { useConfig } from "@/stores/config";
import { useUi } from "@/stores/ui";

beforeEach(() => useConfig.setPath("config.dev_tools", true));

afterEach(() => {
  cleanup();
  useUi.setState(useUi.getInitialState());
  useConfig.setPath("config.dev_tools", false);
});

const show = () =>
  render(
    <TooltipProvider>
      <MapLayers />
      <DebugMenu />
    </TooltipProvider>,
  );

const open = (name = "Debug") =>
  fireEvent.click(screen.getByRole("button", { name }));

test("the menu's button shows only with Developer Tools on, and opening it leaves debug off", () => {
  useConfig.setPath("config.dev_tools", false);
  show();
  expect(screen.queryByRole("button", { name: "Debug" })).toBeNull();
  act(() => useConfig.setPath("config.dev_tools", true));
  open();
  expect(useUi.getState().mapDev).toBe(false);
});

test("Enabled turns debug on and off, and its layers' boxes with it", () => {
  show();
  open();
  const doors = screen.getByRole("checkbox", { name: "Doors" });
  expect(doors).toHaveProperty("disabled", true);
  fireEvent.click(screen.getByRole("switch", { name: "Enabled" }));
  expect(useUi.getState().mapDev).toBe(true);
  expect(doors).toHaveProperty("disabled", false);
  fireEvent.click(doors);
  expect(useUi.getState().mapDoors).toBe(false);
  fireEvent.click(screen.getByRole("switch", { name: "Enabled" }));
  expect(useUi.getState().mapDev).toBe(false);
  expect(doors).toHaveProperty("disabled", true);
});

test("the menu holds every debug layer and says what each pin colour means, and Layers has check types alone", () => {
  show();
  open("Check layers");
  const kinds = screen.getAllByRole("checkbox").length;
  expect(screen.queryByRole("checkbox", { name: /Floor|Rooms/ })).toBeNull();
  open("Check layers");
  open();
  const names = screen
    .getAllByRole("checkbox")
    .map((b) => b.closest("label")?.textContent);
  expect(names).toEqual([
    "Rooms",
    "Zones",
    "Doors",
    "Links",
    "Floor types",
    "Landmarks",
    "Objects",
    "Derived pieces",
    "Hookshot reach",
    "Not mapped",
  ]);
  expect(kinds).toBeGreaterThan(names.length);
  for (const look of Object.values(RULE_LOOKS))
    expect(screen.getByText(look.label)).toBeTruthy();
});
