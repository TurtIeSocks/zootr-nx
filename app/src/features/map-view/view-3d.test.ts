import { expect, test } from "vitest";
import { zoneFloor } from "@/features/map-view/view-3d";

test("a zone lies on its corners' floors, or by its spot while one's height isn't known", () => {
  expect(zoneFloor([[1, 2, 3]], 9)).toEqual({ corners: [[1, 2, 3]] });
  expect(zoneFloor([[1, null, 3]], 9)).toEqual({ near: 9 });
  expect(zoneFloor([], null)).toEqual({ near: 0 });
});
