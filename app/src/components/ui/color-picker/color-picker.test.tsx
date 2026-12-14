import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ColorPicker } from "./color-picker";

// jsdom has no canvas, and says so each time the pad asks for one.
beforeEach(() => {
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("a color picked while open is committed to the recents row on close", () => {
  const onChange = vi.fn();
  const onHistoryChange = vi.fn();
  render(
    <ColorPicker
      value="#ff0000"
      onChange={onChange}
      presets={["#00ff00"]}
      onHistoryChange={onHistoryChange}
    />,
  );
  fireEvent.click(screen.getByRole("button", { name: "Pick a color" }));
  expect(screen.queryByLabelText("recent #00ff00")).toBeNull();
  fireEvent.click(screen.getByLabelText("preset #00ff00"));
  expect(onChange).toHaveBeenCalledTimes(1);
  expect(onHistoryChange).not.toHaveBeenCalled();
  fireEvent.keyDown(document.activeElement ?? document.body, {
    key: "Escape",
  });
  expect(onHistoryChange).toHaveBeenCalledTimes(1);
  fireEvent.click(screen.getByRole("button", { name: "Pick a color" }));
  expect(screen.getAllByLabelText(/^recent /)).toHaveLength(1);
});

test("an onChange that throws after an eye dropper pick is swallowed", async () => {
  vi.stubGlobal(
    "EyeDropper",
    class {
      open = () => Promise.resolve({ sRGBHex: "#00ff00" });
    },
  );
  const rejected = vi.fn();
  process.on("unhandledRejection", rejected);
  const onChange = vi.fn(() => {
    throw new Error("the caller's onChange threw");
  });
  render(<ColorPicker value="#ff0000" onChange={onChange} />);
  fireEvent.click(screen.getByRole("button", { name: "Pick a color" }));
  fireEvent.click(screen.getByLabelText("Pick color from screen"));
  await new Promise((done) => setTimeout(done, 20));
  process.off("unhandledRejection", rejected);
  vi.unstubAllGlobals();
  expect(onChange).toHaveBeenCalledTimes(1);
  expect(rejected).not.toHaveBeenCalled();
});
