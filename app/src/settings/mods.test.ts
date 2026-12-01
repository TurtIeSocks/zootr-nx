import { expect, test } from "vitest";
import { modName, overlaps } from "@/settings/mods";

test("a mod is named for its folder, above romfs when picked there", () => {
  expect(modName("/mods/fake-model-mod")).toBe("fake-model-mod");
  expect(modName("/mods/fake-model-mod/romfs/")).toBe("fake-model-mod");
  expect(modName("C:\\mods\\hd-icons\\romfs")).toBe("hd-icons");
});

test("a mod shares only with the on mods above it, the highest winning", () => {
  const mods = [
    { path: "/a", on: true },
    { path: "/b", on: true },
    { path: "/c", on: false },
    { path: "/d", on: true },
  ];
  const listing = (...files: string[]) => ({ files, code: false });
  const shared = overlaps(mods, {
    "/a": listing("Tex/1", "Tex/2"),
    "/b": listing("Tex/2", "Tex/3"),
    "/c": listing("Tex/3", "Tex/4"),
    "/d": listing("Tex/2", "Tex/3", "Tex/4"),
  });
  expect(shared).toEqual([
    null,
    { count: 1, winner: "a" },
    null,
    { count: 2, winner: "a" },
  ]);
});
