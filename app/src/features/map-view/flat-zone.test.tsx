import { render } from "@testing-library/react";
import { expect, test } from "vitest";
import type { MapShape } from "@/bindings";
import { FlatZone } from "@/features/map-view/flat-zone";

const square = (x: number, side: number): MapShape["rings"][number] => [
  [x, 0],
  [x + side, 0],
  [x + side, side],
  [x, side],
];

const show = (covered: MapShape["rings"]) =>
  render(
    <svg aria-hidden>
      <FlatZone
        rings={[square(0, 10)]}
        covered={covered}
        color="red"
        fillOpacity={0.2}
        lift={0.3}
        strokeWidth={1}
      />
    </svg>,
  ).container;

test("a zone under another floor is dashed there and leaves its tint out", () => {
  const map = show([square(4, 2)]);
  const dashed = map.querySelector("[data-covered]");
  const [open, under] = map.querySelectorAll("clipPath");
  const clip = (e: Element | null | undefined) => e?.getAttribute("clip-path");
  expect(clip(dashed)).toBe(`url(#${under?.id})`);
  expect(clip(map.querySelector('path[fill="red"]'))).toBe(`url(#${open?.id})`);
  expect(map.querySelector('path[fill="transparent"]')).not.toBeNull();
});

test("a zone with nothing over it is drawn whole", () => {
  const map = show([]);
  expect(map.querySelector("clipPath, [data-covered]")).toBeNull();
});
