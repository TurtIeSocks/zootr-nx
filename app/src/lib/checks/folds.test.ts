import { expect, test } from "vitest";
import { folded, isFolded } from "@/lib/checks/folds";

const area = { key: "area Fake Woods", byDefault: false };
const stones = { key: "stones", byDefault: true };

test("a section is as its default until folded otherwise", () => {
  expect(isFolded({}, area)).toBe(false);
  expect(isFolded({}, stones)).toBe(true);
  expect(isFolded({ stones: false }, stones)).toBe(false);
});

test("folds keep only what differs from each default", () => {
  const once = folded({}, [area, stones], true);
  expect(once).toEqual({ "area Fake Woods": true });
  expect(folded(once, [area, stones], false)).toEqual({ stones: false });
});
