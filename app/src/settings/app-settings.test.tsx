import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { commands } from "@/bindings";
import { full } from "@/lib/config";
import { AppSettings } from "@/settings/app-settings";
import { useConfig } from "@/stores/config";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("the page keeps the game dump and saves developer tools", async () => {
  const setConfig = vi
    .spyOn(commands, "setConfig")
    .mockResolvedValue({ status: "ok", data: [] });
  const config = full({ game: "/oot.nup" });
  useConfig.setPath("config", config);
  render(<AppSettings />);
  expect(
    screen.getByRole("heading", { level: 1, name: "Settings" }),
  ).toBeTruthy();
  expect((screen.getByLabelText("Game Dump") as HTMLInputElement).value).toBe(
    "/oot.nup",
  );
  fireEvent.click(screen.getByRole("switch", { name: "Developer Tools" }));
  await vi.waitFor(() =>
    expect(setConfig).toHaveBeenCalledWith({ ...config, dev_tools: true }),
  );
});

test("game assets save from their switch, which needs a dump", async () => {
  const setConfig = vi
    .spyOn(commands, "setConfig")
    .mockResolvedValue({ status: "ok", data: [] });
  useConfig.setPath("config", full({}));
  render(<AppSettings />);
  const name = "Icons from the Game Dump";
  expect(
    screen.getByText(/doesn't include any of the game's art/),
  ).toBeTruthy();
  const toggle = screen.getByRole("switch", { name }) as HTMLButtonElement;
  expect(toggle.getAttribute("aria-checked")).toBe("false");
  expect(toggle.disabled).toBe(true);

  const config = full({ game: "/oot.nup" });
  act(() => useConfig.setPath("config", config));
  expect(toggle.disabled).toBe(false);
  fireEvent.click(toggle);
  await vi.waitFor(() =>
    expect(setConfig).toHaveBeenCalledWith({ ...config, game_assets: true }),
  );
});

test("a newly saved game dump resets the field to it", () => {
  useConfig.setPath("config", full({ game: "/oot.nup" }));
  render(<AppSettings />);
  const dump = () => screen.getByLabelText("Game Dump") as HTMLInputElement;
  fireEvent.change(dump(), { target: { value: "/typed.nup" } });
  act(() => useConfig.setPath("config.game", "/other.nup"));
  expect(dump().value).toBe("/other.nup");
});

test("the update check switch saves its inverse", async () => {
  const setConfig = vi
    .spyOn(commands, "setConfig")
    .mockResolvedValue({ status: "ok", data: [] });
  const config = full({});
  useConfig.setPath("config", config);
  render(<AppSettings />);
  const toggle = screen.getByRole("switch", { name: "Check for Updates" });
  expect(toggle.getAttribute("aria-checked")).toBe("true");
  fireEvent.click(toggle);
  await vi.waitFor(() =>
    expect(setConfig).toHaveBeenCalledWith({
      ...config,
      no_update_check: true,
    }),
  );
});

test("custom files save a folder, and none once cleared", async () => {
  const setConfig = vi
    .spyOn(commands, "setConfig")
    .mockResolvedValue({ status: "ok", data: [] });
  const config = full({ overlay: "/mine" });
  useConfig.setPath("config", config);
  render(<AppSettings />);
  const field = () => screen.getByLabelText("Custom Files") as HTMLInputElement;
  // Game Dump's Save comes first.
  const save = () =>
    fireEvent.click(
      screen.getAllByRole("button", { name: "Save" })[1] as HTMLElement,
    );
  expect(field().value).toBe("/mine");
  fireEvent.change(field(), { target: { value: " /other " } });
  save();
  await vi.waitFor(() =>
    expect(setConfig).toHaveBeenCalledWith({ ...config, overlay: "/other" }),
  );
  act(() => useConfig.setPath("config.overlay", "/other"));
  fireEvent.change(field(), { target: { value: "" } });
  save();
  await vi.waitFor(() =>
    expect(setConfig).toHaveBeenLastCalledWith({ ...config, overlay: null }),
  );
});
