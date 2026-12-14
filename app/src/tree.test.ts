import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "vitest";
import { FEATURES, type Node, TREE } from "@/tree";

const SRC = __dirname;
const ROUTES = join(SRC, "routes");
/** What a rule held to the app's own code skips: the tests and their kit. */
const TESTS = ["!**/*.test.ts", "!**/*.test.tsx", "!app/src/test/**"];

/** Every node with its folder, as its parts under `src/routes`. */
function nodes(
  children: Record<string, Node>,
  at: string[] = [],
): { folder: string[]; node: Node }[] {
  return Object.entries(children).flatMap(([name, node]) => [
    { folder: [...at, name], node },
    ...nodes(node.children ?? {}, [...at, name]),
  ]);
}

const NODES = nodes(TREE);
const FOLDERS = NODES.map((n) => n.folder);

/** The folders in `dir`, by name. */
const dirs = (dir: string) =>
  readdirSync(dir, { withFileTypes: true })
    .filter((e) => e.isDirectory())
    .map((e) => e.name);

test("every node is a folder with an index, and a group has none", () => {
  const wrong = NODES.filter(
    ({ folder, node }) =>
      existsSync(join(ROUTES, ...folder, "index.ts")) ===
      (node.kind === "group"),
  ).map(({ folder }) => folder.join("/"));
  expect(wrong).toEqual([]);
});

test("every folder under routes is in the tree", () => {
  expect(dirs(ROUTES).sort()).toEqual(Object.keys(TREE).sort());
});

test("the features are the folders under features, each with an index", () => {
  expect(dirs(join(SRC, "features")).sort()).toEqual([...FEATURES].sort());
  expect(
    FEATURES.filter(
      (name) => !existsSync(join(SRC, "features", name, "index.ts")),
    ),
  ).toEqual([]);
});

test("a folder under a node is a node of its own, or shared", () => {
  const named = new Set(FOLDERS.map((folder) => folder.join("/")));
  const loose = FOLDERS.flatMap((folder) =>
    dirs(join(ROUTES, ...folder))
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

test("the lint rules cover the whole app", () => {
  const biome = JSON.parse(
    readFileSync(join(SRC, "..", "..", "biome.json"), "utf8"),
  ) as Biome;
  // No rule is held to a list of folders: each reads all of `app/src`, and
  // one that skips anything skips the tests and their kit, no more.
  for (const plugin of biome.plugins) {
    const [first, ...skipped] = plugin.includes;
    expect(first, plugin.path).toBe("app/src/**");
    if (skipped.length > 0) expect(skipped, plugin.path).toEqual(TESTS);
  }
  const cap = biome.overrides.find(
    (o) => "noExcessiveLinesPerFile" in (o.linter?.rules?.style ?? {}),
  );
  expect(cap?.includes).toEqual(["app/src/**/*.tsx", "!**/*.test.tsx"]);
});
