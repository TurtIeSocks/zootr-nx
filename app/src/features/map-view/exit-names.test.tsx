import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { DevLogic, DevRoom } from "@/bindings";
import { OFF } from "@/features/map-view/dev-view";
import { keep, state } from "@/features/map-view/fixture";
import { OutlinedZones } from "@/features/map-view/outlined-zones";
import { createPanel, PanelContext } from "@/features/map-view/panel-store";
import { OnMap } from "@/test/on-map";

const calls = vi.hoisted(() => ({ rooms: vi.fn() }));

vi.mock("@/bindings", () => ({ commands: { devMapRooms: calls.rooms } }));

/** A zone with two doors to Fake Field, and one the map draws nothing of. */
const zone = (part: string, x: number) =>
  ({
    room: 3,
    part,
    part_name: `Fake ${part}`,
    outline: [
      [
        [x, 0],
        [x + 40, 0],
        [x + 40, 40],
      ],
    ],
    heights: [[1, 1, 1]],
    floor: "1F",
    label: [x + 20, 20],
    checks: [],
    exits: [
      { hash: 1, name: "Fake door", to: "FakeField_Child" },
      { hash: 2, name: "Fake other door", to: "FakeField_Child" },
      { hash: 3, name: "Fake house", to: "FakeHouse" },
    ],
  }) as unknown as DevRoom;

afterEach(cleanup);

test("a zone's name has where its exits lead, red where no link gets in", async () => {
  const link = { from_room: 3, from: "b", to: 3, to_part: "c" };
  calls.rooms.mockResolvedValue({
    status: "ok",
    data: { rooms: [zone("b", 0), zone("c", 100)], links: [link] },
  });
  const level = { area: "FakeKeep", age: 0 as const, floor: "1F" };
  const dev = { ...OFF, on: true, logic: { version: 7 } as DevLogic };
  render(
    <PanelContext value={createPanel({ state: state(), level, dev })}>
      <OnMap>
        <OutlinedZones
          area={keep()}
          level={level}
          frame={[0, 0, 200, 200]}
          r={1}
        />
      </OnMap>
    </PanelContext>,
  );
  await act(async () => {});
  const lines = (name: string) => {
    const texts = screen
      .getByRole("button", { name })
      .querySelectorAll("text[fill^='var']");
    return [...texts].map((t) => [t.textContent, t.getAttribute("fill")]);
  };
  const [ink, red] = ["var(--color-ink)", "var(--color-danger)"];
  expect(lines("Zone Fake b")).toEqual([
    ["→ Fake Field", red],
    ["→ Fake house", red],
  ]);
  expect(lines("Zone Fake c")).toEqual([
    ["→ Fake Field", ink],
    ["→ Fake house", ink],
  ]);
});
