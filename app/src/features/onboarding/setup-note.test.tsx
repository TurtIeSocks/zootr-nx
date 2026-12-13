import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { SetupNote } from "@/features/onboarding/setup-note";
import { full } from "@/lib/config";
import { useConfig } from "@/stores/config";
import { useSetup } from "@/stores/setup";
import { useUi } from "@/stores/ui";

afterEach(() => {
  cleanup();
  useSetup.setState({ open: undefined, step: 0 });
  useUi.setPath("welcome.done", false);
});

const TARGET = { name: "Emu", app: "/a", mod_dir: "/m" };

test("it says the dump is missing, and Finish Setting Up reopens the first step", () => {
  useUi.setPath("welcome.done", true);
  useConfig.setPath("config", full({ targets: [TARGET] }));
  render(<SetupNote />);
  expect(screen.getByText(/No game dump yet/)).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Finish Setting Up" }));
  expect(useSetup.getState()).toMatchObject({ open: true, step: 0 });
  expect(useUi.getState().welcome.done).toBe(false);
});

test("with a dump and no target, it opens the step for targets", () => {
  useConfig.setPath("config", full({ game: "/oot.nup" }));
  render(<SetupNote />);
  expect(screen.getByText(/No target yet/)).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Finish Setting Up" }));
  expect(useSetup.getState().step).toBe(1);
});

test("a dump and a target leave nothing to say", () => {
  useConfig.setPath("config", full({ game: "/oot.nup", targets: [TARGET] }));
  render(<SetupNote />);
  expect(
    screen.queryByRole("button", { name: "Finish Setting Up" }),
  ).toBeNull();
});
