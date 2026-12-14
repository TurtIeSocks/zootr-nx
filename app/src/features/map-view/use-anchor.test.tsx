import { act, renderHook } from "@testing-library/react";
import { expect, test } from "vitest";
import { useAnchor } from "@/features/map-view/use-anchor";

/** A box holding a mark per hash, as the map holds its pins. */
function boxOf(...hashes: string[]) {
  const div = document.createElement("div");
  const fill = (...next: string[]) => {
    div.replaceChildren(
      ...next.map((hash) => {
        const mark = document.createElement("g");
        mark.dataset.pin = hash;
        return mark;
      }),
    );
  };
  fill(...hashes);
  return { box: { current: div }, fill };
}

/** The hook's anchor, and how often it drew. */
function anchored(box: { current: HTMLElement }, hash: string | null) {
  let draws = 0;
  const view = renderHook(
    ({ hash }) => {
      draws++;
      return useAnchor(box, hash);
    },
    { initialProps: { hash } },
  );
  return { view, draws: () => draws };
}

/** Lets the box's mutation observer report. */
const settle = () => act(async () => {});

test("it finds the mark on mount, and none for no hash or an unknown one", () => {
  const { box } = boxOf("a", "b");
  expect(anchored(box, "b").view.result.current).toBe(
    box.current.querySelector('[data-pin="b"]'),
  );
  expect(anchored(box, null).view.result.current).toBeNull();
  expect(anchored(box, "z").view.result.current).toBeNull();
});

test("it finds the mark again once the marks under the box are replaced, and null once it's gone", async () => {
  const { box, fill } = boxOf("a", "b");
  const { view } = anchored(box, "b");
  const first = view.result.current;
  expect(first).not.toBeNull();
  act(() => fill("a", "b"));
  await settle();
  const second = view.result.current;
  expect(second).toBe(box.current.querySelector('[data-pin="b"]'));
  expect(second).not.toBe(first);
  act(() => fill("a"));
  await settle();
  expect(view.result.current).toBeNull();
  act(() => fill("a", "b"));
  await settle();
  expect(view.result.current).toBe(box.current.querySelector('[data-pin="b"]'));
});

test("it follows the hash it's given", () => {
  const { box } = boxOf("a", "b");
  const { view } = anchored(box, "a");
  view.rerender({ hash: "b" });
  expect(view.result.current).toBe(box.current.querySelector('[data-pin="b"]'));
});

test("it follows a mark's data-pin changing in place", async () => {
  const { box } = boxOf("a", "b");
  const { view } = anchored(box, "b");
  const lead = box.current.querySelector<HTMLElement>('[data-pin="a"]');
  const twin = box.current.querySelector<HTMLElement>('[data-pin="b"]');
  act(() => {
    lead?.setAttribute("data-pin", "c");
    twin?.setAttribute("data-pin", "d");
  });
  await settle();
  expect(view.result.current).toBeNull();
  act(() => lead?.setAttribute("data-pin", "b"));
  await settle();
  expect(view.result.current).toBe(lead);
});

test("it draws nothing more when what changed isn't its mark, or only a mark's other attributes did", async () => {
  const { box } = boxOf("a", "b");
  const { view, draws } = anchored(box, "b");
  const before = draws();
  const found = view.result.current;
  act(() => {
    box.current.append(document.createElement("g"));
    box.current.querySelector('[data-pin="a"]')?.remove();
    found?.setAttribute("transform", "scale(2)");
  });
  await settle();
  expect(view.result.current).toBe(found);
  expect(draws()).toBe(before);
});

test("it has the new mark by the time the observer's microtask has run, before anything else gets a turn", async () => {
  const { box, fill } = boxOf("a", "b");
  const { view } = anchored(box, "b");
  const first = view.result.current;
  // Outside act, as the page is: the update must not wait for a later task.
  const env = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean };
  env.IS_REACT_ACT_ENVIRONMENT = false;
  try {
    fill("a", "b");
    await Promise.resolve();
  } finally {
    env.IS_REACT_ACT_ENVIRONMENT = true;
  }
  expect(view.result.current).not.toBe(first);
  expect(view.result.current).toBe(box.current.querySelector('[data-pin="b"]'));
});
