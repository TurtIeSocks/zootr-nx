import { expect, test } from "vitest";
import type { HintRead } from "@/bindings";
import {
  heldByCheck,
  heldText,
  hintsByArea,
  saidText,
} from "@/lib/checks/hints";
import { hintSource, row, said } from "@/routes/checks/fixture";

/** Read stones, one for each hint. */
const hints = (...says: HintRead[]) =>
  says.map((one, i) =>
    hintSource({ name: `FakeStone_0${i}`, read: true, says: [one] }),
  );

test("a stone says the area, the check when it names one, or nothing there", () => {
  expect(saidText(said({}))).toBe("Fake Lake hides Fake Bow");
  expect(saidText(said({ place: "Fake Chest" }))).toBe(
    "Fake Chest in Fake Lake hides Fake Bow",
  );
  expect(saidText(said({ item: "" }))).toBe("Fake Lake hides nothing you need");
});

test("a stone says where a way leads", () => {
  const way = { vanilla: "Fake Woods", to: "Fake Desert" };
  const hint = said({ item: "", way });
  expect(saidText(hint)).toBe("Fake Lake to Fake Woods leads to Fake Desert");
  // It's no item of its area's.
  expect(hintsByArea(hints(hint), [])).toEqual({});
});

test("a hint is listed under its check's own area, once", () => {
  const rows = [row("1", "Fake Field", "Fake Chest", { checked: true })];
  const own = said({ hash: "1" });
  expect(hintsByArea(hints(own, own), rows)).toEqual({
    "Fake Field": [{ area: "Fake Lake", item: "Fake Bow", done: true }],
  });
  // Another world's check, and one not on the list, keep the hint's area.
  expect(hintsByArea(hints(said({}), said({ hash: "2" })), rows)).toEqual({
    "Fake Lake": [
      { area: "Fake Lake", item: "Fake Bow", done: false },
      { area: "Fake Lake", item: "Fake Bow", done: false },
    ],
  });
});

test("a barren area is listed where its checks are, once", () => {
  const rows = [row("1", "Fake Field", "Fake Chest")];
  const field = said({ area: "Fake Field", folder: "Fake Field", item: "" });
  // The lake's checks are listed under the field's heading.
  const lake = said({ folder: "Fake Field", item: "" });
  expect(hintsByArea(hints(field, lake, lake), rows)).toEqual({
    "Fake Field": [
      { area: "Fake Field", item: "", done: false },
      { area: "Fake Lake", item: "", done: false },
    ],
  });
});

test("a hint that names many items lists each under its own area", () => {
  const altar = hintSource({
    kind: "special",
    read: true,
    says: [
      said({ hash: "1" }),
      said({ area: "Fake Hill", folder: "", hash: "2" }),
    ],
  });
  const areas = hintsByArea([altar, ...hints(said({ hash: "1" }))], []);
  expect(Object.keys(areas)).toEqual(["Fake Lake", "Fake Hill"]);
  // The stone names the altar's first spot again.
  expect(areas["Fake Lake"]).toHaveLength(1);
});

test("a special hint that names a check says what the check holds", () => {
  const says = [said({ place: "Fake Chest", hash: "1" }), said({ hash: "2" })];
  const teller = hintSource({ kind: "special", read: true, says });
  // Only the one with a place: the other named just an area.
  expect(heldByCheck([teller])).toEqual({ "1": "Fake Bow" });
  expect(heldByCheck([{ ...teller, says: null }])).toEqual({});
  expect(heldByCheck([{ ...teller, kind: "stone" }])).toEqual({});
});

test("what a check holds takes an article unless it's someone's", () => {
  expect(heldText("Bow")).toBe("Holds the Bow");
  expect(heldText("Din's Fire")).toBe("Holds Din's Fire");
});
