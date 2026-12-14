import { expect, test } from "vitest";
import type { ModNote } from "@/bindings";
import {
  fileName,
  kindsOf,
  kindWords,
  modName,
  overlaps,
  textLines,
  tilde,
} from "@/lib/mods";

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
    { count: 1, winner: "a", files: ["Tex/2"] },
    null,
    { count: 2, winner: "a", files: ["Tex/2", "Tex/3"] },
  ]);
});

test("kinds are counted from a listing's top folders, the most first", () => {
  const files = [
    "Model/A.bfres.zs",
    "Model/B.bfres.zs",
    "Model/C.bfres.zs",
    "Tex/A.bntx.zs",
    "Tex/B.bntx.zs",
    "AnimationEvent/A.pack",
    "Sound/A.bars",
    "Mals/EUen.sarc",
    "UI/A.bntx.zs",
    "Pack/A.pack",
    "Elsewhere/A.bin",
    "Pack/B.pack",
  ];
  expect(kindsOf(files).map((k) => [k.kind, k.count])).toEqual([
    ["models", 3],
    ["textures", 2],
    ["packs", 2],
    ["animations", 1],
    ["sounds", 1],
    ["text", 1],
    ["interface", 1],
    ["other", 1],
  ]);
  expect(kindsOf([])).toEqual([]);
});

test("a kind's count reads in its words, one or many", () => {
  expect(kindWords({ kind: "models", count: 1 })).toBe("model");
  expect(kindWords({ kind: "animations", count: 28 })).toBe("animations");
  expect(kindWords({ kind: "text", count: 8 })).toBe("text");
});

test("home is shortened to ~ in a mod's folder", () => {
  // Joined, so no home folder's path is spelled out whole.
  const mac = ["", "Users", "fake", "Mods", "crisp-hud"].join("/");
  expect(tilde(mac)).toBe("~/Mods/crisp-hud");
  expect(tilde("/home/fake/Mods/x")).toBe("~/Mods/x");
  expect(tilde("C:\\Users\\fake\\Mods\\x")).toBe("~\\Mods\\x");
  expect(tilde("/mods/x")).toBe("/mods/x");
});

test("a mod's text lines come from the last seed's notes for it", () => {
  const note = (line: string, name: string, kind: ModNote["kind"]) => ({
    line,
    pieces: ["Mals/EUen.sarc/A.msbt:L1", "Mals/EUen.sarc/A.msbt:L2"],
    name,
    kind,
  });
  const notes = [
    note("low: 2 files left to top", "low", "file"),
    note("low: 2 text lines left as the seed wrote them", "low", "line"),
    note("top: 2 text lines left to x", "top", "line"),
  ];
  expect(textLines(notes, "low")).toEqual([
    {
      line: "2 text lines left as the seed wrote them",
      pieces: notes[1]?.pieces,
    },
  ]);
  expect(textLines(notes, "none")).toEqual([]);
});

test("a file's name is what follows its last slash, of either kind", () => {
  expect(fileName("/a/b/slot.apznx")).toBe("slot.apznx");
  expect(fileName("C:\\a\\slot.apznx")).toBe("slot.apznx");
  expect(fileName("slot.apznx")).toBe("slot.apznx");
});
