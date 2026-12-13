import { expect, test } from "vitest";
import { matches } from "@/routes/dev/tag";

const grass = {
  actor: "Obj_FakeGrass",
  label: null,
  check: "FK Near Fake House Child Grass 3",
  hash: "1804603571840151022",
};

test("a search matches the check's name, any case", () => {
  expect(matches(grass, "fake house child grass")).toBe(true);
  expect(matches(grass, "obj_fakegrass")).toBe(true);
});

test("a search matches a hash by its digits", () => {
  expect(matches(grass, "18046035")).toBe(true);
  expect(matches(grass, "99999")).toBe(false);
});

test("a placement with no check or label matches only its actor and hash", () => {
  const plain = { ...grass, check: null };
  expect(matches(plain, "child grass")).toBe(false);
  expect(matches(plain, "fakegrass")).toBe(true);
});
