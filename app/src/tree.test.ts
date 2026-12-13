import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "vitest";
import { FEATURES, type Node, TREE } from "@/tree";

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

test("every feature in the zone is a folder with an index", () => {
  expect(
    FEATURES.filter(
      (name) => !existsSync(join(SRC, "features", name, "index.ts")),
    ),
  ).toEqual([]);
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

/** Every file under `dir`. */
const files = (dir: string): string[] =>
  readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? files(join(dir, e.name)) : [join(dir, e.name)],
  );

// The lint holds every import to its layer, but can't tell a folder from
// a file: the root files and the shell are the only ones that may import a
// route, so this reads theirs.
test("the root and the shell reach a route through its index", () => {
  const above = [
    join(SRC, "app.tsx"),
    join(SRC, "main.tsx"),
    ...files(join(SRC, "shell")).filter((f) => !f.includes(".test.")),
  ];
  const named = above.flatMap((file) =>
    [...readFileSync(file, "utf8").matchAll(/from "@\/routes\/([^"]+)"/g)].map(
      (m) => m[1] ?? "",
    ),
  );
  expect(named.length).toBeGreaterThan(0);
  expect(
    named.filter((route) => !existsSync(join(ROUTES, route, "index.ts"))),
  ).toEqual([]);
});

interface Biome {
  plugins: { path: string; includes: string[] }[];
  overrides: { includes: string[]; linter?: { rules?: { style?: object } } }[];
}

test("the lint zone is the tree's routes and features", () => {
  const biome = JSON.parse(
    readFileSync(join(SRC, "..", "..", "biome.json"), "utf8"),
  ) as Biome;
  const zone = [
    ...Object.keys(TREE).map((top) => `app/src/routes/${top}`),
    ...FEATURES.map((name) => `app/src/features/${name}`),
  ];
  // A plugin is on for the whole app, or for the zone.
  const zoned = biome.plugins.filter((p) => p.includes[0] !== "app/src/**");
  expect(zoned.length).toBeGreaterThan(0);
  for (const plugin of zoned)
    expect(plugin.includes, plugin.path).toEqual([
      ...zone.map((folder) => `${folder}/**`),
      ...TESTS,
    ]);
  const cap = biome.overrides.find(
    (o) => "noExcessiveLinesPerFile" in (o.linter?.rules?.style ?? {}),
  );
  expect(cap?.includes).toEqual([
    ...zone.map((folder) => `${folder}/**/*.tsx`),
    "!**/*.test.tsx",
  ]);
});
