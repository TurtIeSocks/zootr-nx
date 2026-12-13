import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { commands, type DevLogic } from "@/bindings";
import { CheckPin } from "@/features/map-view/check-pin";
import type { DevView } from "@/features/map-view/dev-view";
import { LogicBanner } from "@/features/map-view/logic-banner";
import { MapLayers } from "@/features/map-view/map-layers";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { RULE_LOOKS } from "@/features/map-view/rule-looks";
import { row } from "@/routes/checks/fixture";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const logic: DevLogic = {
  disk: true,
  error: null,
  rules: { "1": "guess", "2": "impossible" },
  version: 1,
};

const view = (on: boolean, more: Partial<DevView> = {}): DevView => ({
  on,
  undealt: new Set(["2"]),
  pinned: new Set(),
  logic,
  ...more,
});

const pin = (hash: string, on: boolean) =>
  render(
    <PanelContext value={createPanel({ dev: view(on) })}>
      <svg>
        <title>pin</title>
        <CheckPin
          row={row(hash, "Fake Hill", `Chest ${hash}`)}
          x={0}
          z={0}
          r={1}
          picked={false}
          onPick={() => {}}
        />
      </svg>
    </PanelContext>,
  ).container.querySelector("[data-pin]") as SVGGElement;

test("in dev mode a pin's colour is where its rule comes from", () => {
  const guess = pin("1", true);
  expect(guess.dataset.rule).toBe("guess");
  expect(guess.getAttribute("class")).toContain(RULE_LOOKS.guess.className);
  // Undealt, its dashed ring still says.
  expect(pin("2", true).getAttribute("class")).toContain(
    RULE_LOOKS.impossible.className,
  );
  expect(pin("3", true).dataset.rule).toBe("none");
  const off = pin("1", false);
  expect(off.dataset.rule).toBeUndefined();
  expect(off.getAttribute("class")).not.toContain(RULE_LOOKS.guess.className);
});

test("the layers name each rule colour in dev mode alone", () => {
  const legend = (on: boolean) => {
    render(
      <PanelContext value={createPanel({ dev: view(on) })}>
        <MapLayers />
      </PanelContext>,
    );
    fireEvent.click(screen.getByRole("button", { name: "Check layers" }));
  };
  legend(false);
  expect(screen.queryByText("Rule (dev mode)")).toBeNull();
  cleanup();
  legend(true);
  expect(screen.getByText("Rule (dev mode)")).toBeTruthy();
  for (const look of Object.values(RULE_LOOKS))
    expect(screen.getByText(look.label)).toBeTruthy();
});

test("a file that doesn't load says where, and opens there", () => {
  const open = vi
    .spyOn(commands, "devOpen")
    .mockResolvedValue({ status: "ok", data: null });
  const error = {
    path: "areas/fake-hill/checks.toml",
    line: 12,
    message: "check 1: no word `fake`",
  };
  render(
    <PanelContext
      value={createPanel({ dev: view(true, { logic: { ...logic, error } }) })}
    >
      <LogicBanner />
    </PanelContext>,
  );
  expect(screen.getByText(/doesn't load/)).toBeTruthy();
  expect(screen.getByText("check 1: no word `fake`")).toBeTruthy();
  fireEvent.click(
    screen.getByRole("button", { name: "Open areas/fake-hill/checks.toml:12" }),
  );
  expect(open).toHaveBeenCalledWith("areas/fake-hill/checks.toml", 12, false);
});
