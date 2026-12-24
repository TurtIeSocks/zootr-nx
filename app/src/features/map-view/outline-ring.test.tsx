import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { MapCard } from "@/features/map-view/map-card";
import { startOutline } from "@/features/map-view/outline-draft";
import { OutlineRing } from "@/features/map-view/outline-ring";
import { useShell } from "@/stores/shell";

const outline = () => useShell.getState().pages?.outline;

beforeEach(() => {
  // jsdom lays nothing out: screen and world points are one.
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
  act(() =>
    startOutline({
      map: "FakeKeep",
      leaf: "dungeons/fake-keep/room-02-fake-hall",
      room: 2,
      zone: "b",
      floor: "1F",
    }),
  );
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  useShell.setPath("pages.outline", undefined);
});

const ring = () =>
  render(
    <svg aria-label="Map">
      <OutlineRing frame={[0, 0, 100, 100]} r={1} />
    </svg>,
  ).container;

test("clicks add corners, Backspace drops one, a double-click takes its second back, and the first corner closes the ring", () => {
  const map = ring();
  const surface = () => map.querySelector("[data-outline-surface]");
  const click = (x: number, y: number, detail = 1) => {
    const s = surface();
    if (!s) throw new Error("no surface");
    fireEvent.click(s, { clientX: x, clientY: y, detail });
  };
  click(1, 1);
  click(5, 1);
  click(9, 9);
  fireEvent.keyDown(window, { key: "Backspace" });
  click(5, 5);
  click(5, 5, 2);
  click(5, 5);
  expect(outline()?.rings).toEqual([
    [
      [1, 1],
      [5, 1],
      [5, 5],
    ],
  ]);
  const first = map.querySelector('[data-corner="0:0"]');
  if (!first) throw new Error("no corner");
  fireEvent.click(first);
  expect(outline()?.closed).toBe(true);
  expect(surface()).toBeNull();
});

test("a closed outline's corner drags on its own ring, and Escape drops the draft", () => {
  act(() =>
    startOutline(
      {
        map: "FakeKeep",
        leaf: "dungeons/fake-keep/room-02-fake-hall",
        room: 2,
        zone: "b",
        floor: "1F",
      },
      [
        [
          [0, 0],
          [9, 0],
          [9, 9],
        ],
        [
          [5, 1],
          [8, 1],
          [8, 4],
        ],
      ],
    ),
  );
  const map = ring();
  expect(map.querySelectorAll("[data-corner]")).toHaveLength(6);
  const corner = map.querySelector('[data-corner="1:2"]');
  if (!corner) throw new Error("no corner");
  fireEvent.pointerDown(corner, { pointerId: 1, clientX: 8, clientY: 4 });
  fireEvent.pointerMove(corner, { pointerId: 1, clientX: 6, clientY: 7 });
  fireEvent.pointerUp(corner, { pointerId: 1 });
  expect(outline()?.rings[1]?.[2]).toEqual([6, 7]);
  expect(outline()?.rings[0]?.[2]).toEqual([9, 9]);
  fireEvent.keyDown(window, { key: "Escape" });
  expect(outline()).toBeUndefined();
});

test("Escape stops the draft before an open card sees it", async () => {
  const anchor = document.body.appendChild(document.createElement("div"));
  const onClose = vi.fn();
  render(
    <MapCard anchor={anchor} onClose={onClose} label="Check detail">
      card
    </MapCard>,
  );
  const drawn = render(
    <svg aria-label="Map">
      <OutlineRing frame={[0, 0, 100, 100]} r={1} />
    </svg>,
  );
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(outline()).toBeUndefined();
  expect(onClose).not.toHaveBeenCalled();
  // With the draft gone, so is its ring.
  drawn.unmount();
  fireEvent.keyDown(document.body, { key: "Escape" });
  expect(onClose).toHaveBeenCalled();
});
