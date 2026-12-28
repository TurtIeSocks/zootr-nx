import { act, render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { ZoneFill } from "@/features/map-view/zone-fill";
import { useUi } from "@/stores/ui";

test("says how solid zones are, off limits while debug is off", () => {
  act(() => useUi.setState({ mapDev: true, mapZoneFill: 0.45 }));
  render(<ZoneFill />);
  const slider = () => screen.getByRole("slider");
  expect(slider().getAttribute("aria-valuenow")).toBe("0.45");
  expect(screen.getByText("45%")).toBeTruthy();
  expect(slider().hasAttribute("data-disabled")).toBe(false);

  act(() => useUi.setState({ mapDev: false }));
  expect(slider().hasAttribute("data-disabled")).toBe(true);
});
