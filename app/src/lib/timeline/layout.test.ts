import { expect, test } from "vitest";
import type { Moment } from "@/bindings";
import { elapsed, lay, span } from "@/lib/timeline/layout";

const check = (time: number, name: string): Moment => ({
  time,
  what: {
    kind: "check",
    hash: name,
    name,
    area_name: "Fake Area",
    item_name: `Fake ${name}`,
    got: { kind: "trap" },
  },
});

const area = (time: number, area_name: string): Moment => ({
  time,
  what: { kind: "area", area_name, age: "Child" },
});

/** What each laid row is, in a word. */
const shown = (moments: Moment[], areas = true) =>
  lay(moments, areas).rows.map((r) =>
    r.kind === "break"
      ? `break ${r.seconds}`
      : `${r.moment.what.kind === "check" ? r.moment.what.name : r.moment.what.area_name} ${elapsed(r.elapsed)}`,
  );

test("elapsed time reads hours, minutes and seconds", () => {
  expect(elapsed(0)).toBe("0:00:00");
  expect(elapsed(61)).toBe("0:01:01");
  expect(elapsed(6130)).toBe("1:42:10");
});

test("a span reads in hours and minutes", () => {
  expect(span(20 * 60)).toBe("20 m");
  expect(span(7800)).toBe("2 h 10 m");
  expect(span(7200)).toBe("2 h");
});

test("each row says how long after the first moment it came", () => {
  expect(
    shown([area(1000, "Hill"), check(1090, "A"), check(1600, "B")]),
  ).toEqual(["Hill 0:00:00", "A 0:01:30", "B 0:10:00"]);
});

test("a gap over fifteen minutes is a break left out of the elapsed time", () => {
  const moments = [
    check(0, "A"),
    check(900, "B"),
    // Over by a second.
    check(900 + 901, "C"),
    check(900 + 901 + 60, "D"),
  ];
  expect(shown(moments)).toEqual([
    "A 0:00:00",
    "B 0:15:00",
    "break 901",
    "C 0:15:00",
    "D 0:16:00",
  ]);
  expect(lay(moments, true).length).toBe(960);
});

test("hiding areas keeps the elapsed times and the breaks", () => {
  const moments = [check(0, "A"), area(2000, "Hill"), check(2060, "B")];
  // The break falls before the area, which is hidden: it shows before B.
  expect(shown(moments, false)).toEqual([
    "A 0:00:00",
    "break 2000",
    "B 0:01:00",
  ]);
  expect(lay(moments, false).checks).toBe(2);
});

test("a timeline with no moments has no length", () => {
  expect(lay([], true)).toEqual({ rows: [], checks: 0, length: 0 });
});
