import { fireEvent } from "@testing-library/react";
import { vi } from "vitest";

/** jsdom lays nothing out: from here on screen and map points are one. Undo
 * it with `vi.unstubAllGlobals`. */
export function flatMap() {
  const same = { inverse: () => same } as unknown as DOMMatrix;
  SVGElement.prototype.setPointerCapture = vi.fn();
  SVGElement.prototype.releasePointerCapture = vi.fn();
  (SVGSVGElement.prototype as SVGSVGElement).getScreenCTM = () => same;
  vi.stubGlobal(
    "DOMPoint",
    class {
      constructor(
        readonly x: number,
        readonly y: number,
      ) {}
      matrixTransform() {
        return this;
      }
    },
  );
}

/** The element `selector` finds. */
export function found(selector: string) {
  const el = document.querySelector(selector);
  if (!el) throw new Error(`no ${selector}`);
  return el;
}

/** Presses on `el` and drags it over `points`, from the first. */
export function drag(el: Element, points: [number, number][], button = 0) {
  const at = ([clientX, clientY] = [0, 0] as [number, number]) => ({
    pointerId: 1,
    clientX,
    clientY,
  });
  fireEvent.pointerDown(el, { ...at(points[0]), button });
  for (const p of points.slice(1))
    fireEvent.pointerMove(el, { ...at(p), buttons: 1 });
  fireEvent.pointerUp(el, at(points.at(-1)));
  fireEvent.click(el);
}

/** Presses the undo keys, or with `shiftKey` the redo ones. */
export const press = (
  more: KeyboardEventInit = {},
  el: Element | Window = window,
) => fireEvent.keyDown(el, { key: "z", metaKey: true, ...more });
