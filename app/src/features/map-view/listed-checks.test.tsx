import {
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { TAG_NAMES } from "@/features/map-view/check-query";
import { ListedChecks } from "@/features/map-view/listed-checks";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { row } from "@/routes/checks/fixture";
import { useUi } from "@/stores/ui";

afterEach(cleanup);

test("a check the room hints at is marked in the list", () => {
  const hint = { hash: "1", item: "Hookshot", player: "Zelda" };
  render(
    <ListedChecks
      here={[
        row("1", "Kokiri Forest", "Mido's Chest", { hint }),
        row("2", "Kokiri Forest", "Saria's Chest"),
      ]}
      off={[]}
    />,
  );
  const hinted = screen.getByRole("button", { name: /Mido's Chest/ });
  const plain = screen.getByRole("button", { name: /Saria's Chest/ });
  expect(hinted.textContent).toContain("(hinted)");
  expect(hinted.querySelector(".outline-ap-ink")).toBeTruthy();
  expect(plain.querySelector(".outline-ap-ink")).toBeNull();
});

const listed = (on: boolean) => {
  const dev = { on, undealt: new Set<string>(), pinned: new Set<string>() };
  return render(
    <PanelContext value={createPanel({ dev: dev })}>
      <ListedChecks
        here={[row("1", "Kokiri Forest", "Mido's Chest")]}
        off={[]}
      />
    </PanelContext>,
  );
};

test("dev mode shows a chip for each tag, and a click adds it to the query", () => {
  useUi.setPath("map.query", "");
  listed(true);
  const search = screen.getByRole("textbox", { name: "Filter checks" });
  expect(
    within(screen.getByRole("list", { name: "Tags" })).getAllByRole("button")
      .length,
  ).toBe(TAG_NAMES.length);
  fireEvent.click(screen.getByRole("button", { name: "hash:" }));
  expect(useUi.getPath("map.query")).toBe("hash:");
  expect(document.activeElement).toBe(search);
  fireEvent.change(search, { target: { value: "mido" } });
  fireEvent.click(screen.getByRole("button", { name: "needs:" }));
  expect(useUi.getPath("map.query")).toBe("mido needs:");
});

test("out of dev mode there are no tag chips", () => {
  listed(false);
  expect(screen.queryByRole("list", { name: "Tags" })).toBeNull();
});
