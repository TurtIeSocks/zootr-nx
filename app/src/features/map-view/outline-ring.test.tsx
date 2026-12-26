import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { MapCard } from "@/features/map-view/map-card";
import { startOutline } from "@/features/map-view/outline-draft";
import { OutlineRing } from "@/features/map-view/outline-ring";
import type { Rings } from "@/lib/map/rings";
import { toast, toasts } from "@/lib/toast";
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
  for (const t of toasts()) toast.dismiss(t.id);
});

const ring = () =>
  render(
    <svg aria-label="Map">
      <OutlineRing frame={[0, 0, 100, 100]} r={1} />
    </svg>,
  ).container;

const dot = (map: Element, at: string) => {
  const c = map.querySelector(`[data-corner="${at}"]`);
  if (!c) throw new Error(`no corner ${at}`);
  return c;
};

const clicker =
  (map: Element) =>
  (x: number, y: number, detail = 1) => {
    const s = map.querySelector("[data-outline-surface]");
    if (!s) throw new Error("no surface");
    fireEvent.click(s, { clientX: x, clientY: y, detail });
  };

const undo = () => fireEvent.keyDown(window, { key: "z", metaKey: true });

const TRIANGLE: Rings = [
  [
    [0, 0],
    [9, 0],
    [9, 9],
  ],
];

const SQUARE: Rings = [[...(TRIANGLE[0] ?? []), [0, 9]]];

/** Draws over a closed outline of `rings`. */
const closed = (rings: Rings) => {
  act(() =>
    startOutline(
      {
        map: "FakeKeep",
        leaf: "dungeons/fake-keep/room-02-fake-hall",
        room: 2,
        zone: "b",
        floor: "1F",
      },
      rings,
    ),
  );
  return ring();
};

test("clicks add corners, two quick ones two, and one on a corner none, until the first closes the ring", () => {
  const map = ring();
  const click = clicker(map);
  click(1, 1);
  click(5, 1);
  click(5, 5, 2);
  fireEvent.click(dot(map, "0:2"), { detail: 2 });
  expect(outline()?.rings).toEqual([
    [
      [1, 1],
      [5, 1],
      [5, 5],
    ],
  ]);
  fireEvent.click(dot(map, "0:0"));
  expect(outline()?.closed).toBe(true);
  expect(map.querySelector("[data-outline-surface]")).toBeNull();
});

test("⌘Z, Ctrl+Z and Backspace undo the close, a delete and a corner in turn, and nothing once at the start", () => {
  const map = ring();
  const click = clicker(map);
  click(1, 1);
  click(5, 1);
  click(5, 5);
  click(1, 5);
  fireEvent.contextMenu(dot(map, "0:1"));
  const left = [
    [1, 1],
    [5, 5],
    [1, 5],
  ];
  expect(outline()?.rings).toEqual([left]);
  fireEvent.click(dot(map, "0:0"));
  expect(outline()?.closed).toBe(true);
  undo();
  expect(outline()).toMatchObject({ closed: false, rings: [left] });
  fireEvent.keyDown(window, { key: "z", ctrlKey: true });
  expect(outline()?.rings[0]).toHaveLength(4);
  fireEvent.keyDown(window, { key: "Backspace" });
  expect(outline()?.rings[0]).toHaveLength(3);
  for (let i = 0; i < 5; i++) undo();
  expect(outline()).toMatchObject({ closed: false, rings: [] });
});

test("in a text box ⌘Z and Backspace are the text's", () => {
  const map = ring();
  clicker(map)(1, 1);
  const { container } = render(<input />);
  const field = container.querySelector("input") as HTMLInputElement;
  fireEvent.keyDown(field, { key: "z", metaKey: true });
  fireEvent.keyDown(field, { key: "Backspace" });
  expect(outline()?.rings[0]).toHaveLength(1);
});

test("a drag is one change to undo, and a right press doesn't start one", () => {
  const map = closed(TRIANGLE);
  const corner = dot(map, "0:2");
  fireEvent.pointerDown(corner, { pointerId: 1, button: 2 });
  fireEvent.pointerMove(corner, { pointerId: 1, clientX: 1, clientY: 7 });
  expect(outline()?.rings).toEqual(TRIANGLE);
  fireEvent.pointerDown(corner, { pointerId: 1 });
  for (const y of [7, 6, 5])
    fireEvent.pointerMove(corner, { pointerId: 1, clientX: 1, clientY: y });
  fireEvent.pointerUp(corner, { pointerId: 1 });
  expect(outline()?.rings[0]?.[2]).toEqual([1, 5]);
  undo();
  expect(outline()).toMatchObject({ closed: true, rings: TRIANGLE });
});

test("a right-click deletes a closed ring's corner down to three, then says why not", () => {
  const map = closed(SQUARE);
  fireEvent.contextMenu(dot(map, "0:3"));
  expect(outline()?.rings).toEqual(TRIANGLE);
  fireEvent.contextMenu(dot(map, "0:0"));
  expect(outline()?.rings).toEqual(TRIANGLE);
  expect(toasts()[0]?.text).toBe("An outline keeps at least 3 corners");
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
