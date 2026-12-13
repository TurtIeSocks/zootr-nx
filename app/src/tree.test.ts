import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "vitest";
import { type Node, TREE } from "@/tree";

const SRC = __dirname;
const ROUTES = join(SRC, "routes");
const TESTS = ["!**/*.test.ts", "!**/*.test.tsx"];

/** Every node's folder, as its parts under `src/routes`. */
function folders(
  children: Record<string, Node>,
  at: string[] = [],
): string[][] {
  return Object.entries(children).flatMap(([name, node]) => [
    [...at, name],
    ...folders(node.children ?? {}, [...at, name]),
  ]);
}

const FOLDERS = folders(TREE);

/** The folders inside one, by name. */
const inside = (folder: string[]) =>
  readdirSync(join(ROUTES, ...folder), { withFileTypes: true })
    .filter((e) => e.isDirectory())
    .map((e) => e.name);

test("every node is a folder with an index", () => {
  const missing = FOLDERS.filter(
    (folder) => !existsSync(join(ROUTES, ...folder, "index.ts")),
  ).map((folder) => folder.join("/"));
  expect(missing).toEqual([]);
});

test("a folder under a node is a node of its own, or shared", () => {
  const named = new Set(FOLDERS.map((folder) => folder.join("/")));
  const loose = FOLDERS.flatMap((folder) =>
    inside(folder)
      .filter((name) => name !== "shared")
      .map((name) => [...folder, name].join("/"))
      .filter((path) => !named.has(path)),
  );
  expect(loose).toEqual([]);
});

interface Biome {
  plugins: { path: string; includes: string[] }[];
  overrides: { includes: string[]; linter?: { rules?: { style?: object } } }[];
}

test("the lint zone is the tree's routes", () => {
  const biome = JSON.parse(
    readFileSync(join(SRC, "..", "..", "biome.json"), "utf8"),
  ) as Biome;
  const tops = Object.keys(TREE);
  // A plugin is on for the whole app, or for the zone.
  const zoned = biome.plugins.filter((p) => p.includes[0] !== "app/src/**");
  expect(zoned.length).toBeGreaterThan(0);
  for (const plugin of zoned)
    expect(plugin.includes, plugin.path).toEqual([
      ...tops.map((top) => `app/src/routes/${top}/**`),
      ...TESTS,
    ]);
  const cap = biome.overrides.find(
    (o) => "noExcessiveLinesPerFile" in (o.linter?.rules?.style ?? {}),
  );
  expect(cap?.includes).toEqual([
    ...tops.map((top) => `app/src/routes/${top}/**/*.tsx`),
    "!**/*.test.tsx",
  ]);
});
