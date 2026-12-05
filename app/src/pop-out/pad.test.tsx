import { act, cleanup, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { type Box, nearest, press } from "@/pop-out/pad";

vi.mock("@/bindings", () => ({ commands: {}, events: {} }));
afterEach(cleanup);

const box = (left: number, top: number, w = 10, h = 10): Box => ({
  left,
  top,
  right: left + w,
  bottom: top + h,
});

test("the nearest control that way is the one in line, then the nearer", () => {
  const from = box(0, 0);
  const below = box(0, 40);
  const offSide = box(30, 15);
  expect(nearest(from, [offSide, below], "down")).toBe(1);
  expect(nearest(from, [below, box(0, 20)], "down")).toBe(1);
  expect(nearest(from, [offSide, below], "right")).toBe(0);
});

test("nothing that way leaves the controller where it is", () => {
  expect(nearest(box(0, 0), [box(0, 40), box(30, 0)], "up")).toBeUndefined();
  // A control beside it, middle level, isn't above or below.
  expect(nearest(box(0, 0), [box(30, 0)], "down")).toBeUndefined();
});

function Values({ onPick }: { onPick: (v: string) => void }) {
  const [v, setV] = useState("b");
  const [n, setN] = useState(5);
  return (
    <>
      <select
        aria-label="Letter"
        value={v}
        onChange={(e) => {
          setV(e.target.value);
          onPick(e.target.value);
        }}
      >
        <option>a</option>
        <option>b</option>
        <option>c</option>
      </select>
      <input
        aria-label="Count"
        type="number"
        value={n}
        onChange={(e) => setN(Number(e.target.value))}
      />
    </>
  );
}

test("left and right on a value change it, and A puts a field to typing", () => {
  const onPick = vi.fn();
  render(<Values onPick={onPick} />);
  const select = screen.getByRole("combobox", { name: "Letter" });
  const count = screen.getByRole("spinbutton", { name: "Count" });
  select.focus();
  // The first press shows where the controller is.
  act(() => press("right"));
  expect(select.hasAttribute("data-pad-focus")).toBe(true);
  act(() => press("right"));
  expect(onPick).toHaveBeenLastCalledWith("c");
  act(() => press("left"));
  act(() => press("left"));
  expect(onPick).toHaveBeenLastCalledWith("a");
  // Onto the number, by hand: jsdom lays nothing out.
  select.removeAttribute("data-pad-focus");
  count.setAttribute("data-pad-focus", "");
  act(() => press("right"));
  expect((count as HTMLInputElement).value).toBe("6");
  expect(document.activeElement).not.toBe(count);
  act(() => press("a"));
  expect(document.activeElement).toBe(count);
});
