import { act, render } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import type { MapShape } from "@/bindings";
import type { Point } from "@/lib/map/levels";
import { fakeStage } from "@/test/fake-stage";
import type { Draped } from "./drapes";
import { steer } from "./steer";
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
    const made = tints.lay(el);
    made.shape(shape, name !== "still");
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

test("a press on what lies on the ground is its own, and so is the click that ends it", async () => {
  const { stage } = fakeStage(() => [1, 0, 1]);
  stage.el.append(stage.canvas);
  const said = vi.fn();
  const { container } = render(
    <svg aria-label="map">
      {/* biome-ignore lint/a11y/noStaticElementInteractions: as the map's own */}
      <g
        onPointerDown={(e) => said("press", e.pointerId, e.shiftKey)}
        onClick={() => said("click")}
      />
    </svg>,
    { container: document.body.appendChild(stage.el) },
  );
  stage.el.append(stage.canvas);
  const tints = openTints(stage, async () => [square(8)]);
  const nothing = vi.fn();
  const stops = [
    touch(stage, tints, () => {}),
    steer(stage, () => {}, nothing, {
      pick: () => null,
      show() {},
      pinned: () => false,
    }),
  ];
  const el = container.querySelector("g");
  if (!el) throw new Error("no shape");
  const laid = tints.lay(el);
  laid.shape(shape, true);
  laid.look(look);
  await act(frame);
  const send = (type: string, on: Element) =>
    act(() => {
      on.dispatchEvent(
        new PointerEvent(type, { bubbles: true, pointerId: 7, shiftKey: true }),
      );
    });
  send("pointerdown", stage.canvas);
  expect(said.mock.calls).toEqual([["press", 7, true]]);
  // The shape has the pointer from there on.
  send("pointerup", el);
  expect(said).toHaveBeenLastCalledWith("click");
  expect(said).toHaveBeenCalledTimes(2);
  expect(nothing).not.toHaveBeenCalled();
  for (const stop of stops) stop();
  tints.close();
});

test("a shape laid out anew shows the last one until it's in, and asks for one at a time", async () => {
  const { stage } = fakeStage();
  const answers: ((made: Draped[]) => void)[] = [];
  const lay = vi.fn(
    (_: MapShape[]) =>
      new Promise<Draped[]>((answer) => {
        answers.push(answer);
      }),
  );
  const tints = openTints(stage, lay);
  const el = document.createElementNS("http://www.w3.org/2000/svg", "g");
  const laid = tints.lay(el);
  const at = (x: number): MapShape => ({ rings: [[[x, 0]]], on: { near: 0 } });
  const covers = (x: number) => tints.under([x, 0, 1]) !== null;
  laid.look(look);
  laid.shape(at(1), true);
  await frame();
  answers[0]?.([square(8)]);
  await frame();
  expect(covers(6)).toBe(true);
  for (const x of [2, 3, 4]) {
    laid.shape(at(x), true);
    await frame();
  }
  expect(lay.mock.calls.map(([s]) => s[0])).toEqual([at(1), at(2)]);
  expect(covers(6)).toBe(true);
  answers[1]?.([square(4)]);
  await frame();
  expect(covers(6)).toBe(false);
  expect(covers(3)).toBe(true);
  // The last of those asked for meanwhile, not each.
  expect(lay.mock.calls.map(([s]) => s[0])).toEqual([at(1), at(2), at(4)]);
  laid.drop();
  answers[2]?.([square(8)]);
  await frame();
  expect(covers(3)).toBe(false);
  tints.close();
});

test("a shape dragged is laid out once it's let go", async () => {
  const { stage } = fakeStage();
  const lay = vi.fn(async (_: MapShape[]) => [square(8)]);
  const tints = openTints(stage, lay);
  const stop = touch(stage, tints, () => {});
  const el = document.createElementNS("http://www.w3.org/2000/svg", "g");
  const laid = tints.lay(el);
  const at = (x: number): MapShape => ({ rings: [[[x, 0]]], on: { near: 0 } });
  laid.look(look);
  laid.shape(at(1), true);
  await frame();
  stage.el.dispatchEvent(new PointerEvent("pointerdown"));
  for (const x of [2, 3]) {
    laid.shape(at(x), true);
    await frame();
  }
  expect(lay).toHaveBeenCalledTimes(1);
  window.dispatchEvent(new PointerEvent("pointerup"));
  await frame();
  expect(lay).toHaveBeenCalledTimes(2);
  expect(lay).toHaveBeenLastCalledWith([at(3)]);
  stop();
  tints.close();
});
