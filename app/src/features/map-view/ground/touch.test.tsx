import { act, render } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import type { MapShape } from "@/bindings";
import type { Point } from "@/lib/map/levels";
import { fakeStage } from "@/test/fake-stage";
import type { Draped } from "./drapes";
import { openTints } from "./tints";
import { touch } from "./touch";

const frame = () => new Promise((f) => requestAnimationFrame(f));

/** A floor `size` m square at height 0, from 0,0. */
const square = (size: number): Draped => {
  const [a, b, c, d] = [
    [0, 0, 0],
    [0, 0, size],
    [size, 0, size],
    [size, 0, 0],
  ] as [Point, Point, Point, Point];
  const triangles = new Float32Array([a, b, c, a, c, d].flat());
  return { triangles, borders: [], box: [0, 0, size, size] };
};

const shape: MapShape = { rings: [], on: { near: 0 } };
const look = {
  color: "red",
  fill: 0.2,
  lift: 0.5,
  line: 0,
  lineOpacity: 1,
  dashed: false,
};

test("what lies on the ground gets the pointer's events, the last laid first", async () => {
  let at: Point | null = [1, 0, 1];
  const { stage } = fakeStage(() => at);
  const said = vi.fn();
  const { container } = render(
    <svg aria-label="map">
      {["big", "small", "still"].map((name) => (
        // biome-ignore lint/a11y/noStaticElementInteractions: as the map's own
        // biome-ignore lint/a11y/useKeyWithClickEvents: as the map's own
        <g
          key={name}
          id={name}
          onPointerEnter={() => said(`onto ${name}`)}
          onPointerLeave={() => said(`off ${name}`)}
          onClick={() => said(`click ${name}`)}
        />
      ))}
    </svg>,
    { container: document.body.appendChild(stage.el) },
  );
  const tints = openTints(stage, async (shapes) =>
    shapes.map((_, i) => square([8, 4, 8][i] ?? 0)),
  );
  const stop = touch(stage, tints, () => {});
  const laid = ["big", "small", "still"].map((name) => {
    const el = container.querySelector<SVGGElement>(`#${name}`);
    if (!el) throw new Error(name);
    const made = tints.lay(el, shape, name !== "still");
    made.look(look);
    return made;
  });
  await act(frame);

  const go = async (to: Point | null) => {
    at = to;
    stage.el.prepend(stage.canvas);
    await act(async () => {
      stage.canvas.dispatchEvent(
        new PointerEvent("pointermove", { bubbles: true }),
      );
      await frame();
    });
    const heard = said.mock.calls.flat();
    said.mockClear();
    return heard;
  };
  expect(await go([1, 0, 1])).toEqual(["onto small"]);
  expect(await go([2, 0, 1])).toEqual([]);
  expect(await go([6, 0, 1])).toEqual(["off small", "onto big"]);
  act(() => {
    expect(stage.clicked(new PointerEvent("pointerup"))).toBe(true);
  });
  expect(said).toHaveBeenCalledWith("click big");
  said.mockClear();
  // A floor over it, and nothing.
  expect(await go([6, 4, 1])).toEqual(["off big"]);
  expect(await go(null)).toEqual([]);
  expect(stage.clicked(new PointerEvent("pointerup"))).toBe(false);
  laid[1]?.drop();
  expect(await go([1, 0, 1])).toEqual(["onto big"]);
  stop();
  tints.close();
});
