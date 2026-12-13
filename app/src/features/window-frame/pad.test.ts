import { afterEach, expect, test, vi } from "vitest";
import { type Box, nearest, press } from "@/features/window-frame/pad";

vi.mock("@/bindings", () => ({ commands: {}, events: {} }));
afterEach(() => {
  document.body.innerHTML = "";
});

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

/** A select and a number field on the page, and what each last said. */
function values() {
  document.body.innerHTML = `
    <select aria-label="Letter"><option>a</option><option selected>b</option><option>c</option></select>
    <input aria-label="Count" type="number" value="5">`;
  const select = document.querySelector("select") as HTMLSelectElement;
  const count = document.querySelector("input") as HTMLInputElement;
  const picked = vi.fn();
  select.addEventListener("change", () => picked(select.value));
  return { select, count, picked };
}

test("left and right on a value change it, and A puts a field to typing", () => {
  const { select, count, picked } = values();
  select.focus();
  // The first press shows where the controller is.
  press("right");
  expect(select.hasAttribute("data-pad-focus")).toBe(true);
  press("right");
  expect(picked).toHaveBeenLastCalledWith("c");
  press("left");
  press("left");
  expect(picked).toHaveBeenLastCalledWith("a");
  // Onto the number, by hand: jsdom lays nothing out.
  select.removeAttribute("data-pad-focus");
  count.setAttribute("data-pad-focus", "");
  press("right");
  expect(count.value).toBe("6");
  expect(document.activeElement).not.toBe(count);
  press("a");
  expect(document.activeElement).toBe(count);
});
