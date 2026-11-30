import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { row } from "@/checks/fixture";
import { MapList } from "@/map/map-list";

test("a check the room hints at is marked in the list", () => {
  const hint = { hash: "1", item: "Hookshot", player: "Zelda" };
  render(
    <MapList
      here={[
        row("1", "Kokiri Forest", "Mido's Chest", { hint }),
        row("2", "Kokiri Forest", "Saria's Chest"),
      ]}
      off={[]}
      picked={null}
      onPick={() => {}}
      onHover={() => {}}
    />,
  );
  const hinted = screen.getByRole("button", { name: /Mido's Chest/ });
  const plain = screen.getByRole("button", { name: /Saria's Chest/ });
  expect(hinted.textContent).toContain("(hinted)");
  expect(hinted.querySelector(".outline-ap-ink")).toBeTruthy();
  expect(plain.querySelector(".outline-ap-ink")).toBeNull();
});
