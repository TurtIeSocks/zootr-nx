import { render } from "@testing-library/react";
import { expect, test } from "vitest";
import type { Row } from "@/bindings";
import { row } from "@/checks/fixture";
import { CheckPin } from "@/map/pins";

const ring = (r: Row) =>
  render(
    <svg>
      <title>pin</title>
      <CheckPin row={r} x={0} z={0} r={1} picked={false} onPick={() => {}} />
    </svg>,
  ).container.querySelector("[data-hint]");

test("a pin the room hints at wears a purple ring", () => {
  const hint = { hash: "1", item: "Hookshot", player: "Zelda" };
  const hinted = ring(row("1", "Kokiri Forest", "Chest", { hint }));
  expect(hinted?.getAttribute("stroke")).toBe("var(--color-ap-ink)");
  expect(ring(row("2", "Kokiri Forest", "Chest"))).toBeNull();
});
