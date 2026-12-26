import { expect, test } from "vitest";
import { movedSaid } from "@/features/map-view/outline-moved";

const none = { checks: 0, switches: 0, exits: 0 };

test("what moved, in words, back to the area or the room", () => {
  expect(movedSaid({ joined: none, left: { ...none, checks: 2 } }, null)).toBe(
    "2 checks went back to the area",
  );
  expect(
    movedSaid(
      {
        joined: { checks: 1, switches: 2, exits: 1 },
        left: { ...none, switches: 1 },
      },
      "1F",
    ),
  ).toBe(
    "1 switch went back to the room, 1 check, 2 switches and 1 exit joined the zone",
  );
  expect(movedSaid({ joined: none, left: none }, null)).toBe("Nothing moved");
});
