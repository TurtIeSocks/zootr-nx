import { expect, test } from "vitest";
import { zoneFloor } from "@/features/map-view/view-3d";

test("a zone lies on its corners' floors, or by its spot while a corner comes or goes", () => {
  const ring = [
    [0, 0],
    [4, 0],
    [4, 4],
  ] as [number, number][];
  const heights = [[1, 2, 3]];
  expect(zoneFloor([ring], heights, 9)).toEqual({ corners: heights });
  expect(zoneFloor([[...ring, [0, 4]]], heights, 9)).toEqual({ near: 9 });
  expect(zoneFloor([ring, ring], heights, null)).toEqual({ near: 0 });
});
