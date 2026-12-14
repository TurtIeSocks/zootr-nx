import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "vitest";

const SRC = join(__dirname, "..");
const BARE = join(SRC, "..", "lint", "bare.grit");
const APART = join(SRC, "..", "lint", "stand-apart.grit");
const LISTED = join(SRC, "..", "lint", "lib", "stores.js");

/** Every source file under `src`, tests left out. */
function sources(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const path = join(dir, e.name);
    if (e.isDirectory()) return sources(path);
    return /\.tsx?$/.test(e.name) && !/\.test\.tsx?$/.test(e.name)
      ? [path]
      : [];
  });
}

/** The store hooks the app defines: `const useX = create...(`. */
function stores(): string[] {
  const found = sources(SRC).flatMap((path) =>
    [
      ...readFileSync(path, "utf8").matchAll(
        /const (use\w+) = create\w*(?:<[^>]*>)?\(/g,
      ),
    ].flatMap((m) => (m[1] ? [m[1]] : [])),
  );
  return [...new Set(found)].sort();
}

/** The store hooks `lint/bare.grit` refuses to see called bare. */
function linted(): string[] {
  const grit = readFileSync(BARE, "utf8");
  return [...grit.matchAll(/`(use\w+)`/g)]
    .flatMap((m) => (m[1] ? [m[1]] : []))
    .sort();
}

test("the bare-store lint rule names every store hook", () => {
  expect(linted()).toEqual(stores());
});

/** The hooks `lint/stand-apart.grit` groups as store subscriptions. */
function grouped(): string[] {
  const grit = readFileSync(APART, "utf8");
  const list = grit.slice(
    grit.indexOf("pattern store()"),
    grit.indexOf("pattern kind("),
  );
  return [...list.matchAll(/"(use\w+)"/g)]
    .flatMap((m) => (m[1] ? [m[1]] : []))
    .sort();
}

test("the spacing lint rule groups every store hook, and usePath", () => {
  expect(grouped()).toEqual([...stores(), "usePath"].sort());
});

/** The store hooks `lint/lib/stores.js` lists for the plugins. */
function listed(): string[] {
  return [...readFileSync(LISTED, "utf8").matchAll(/"(use\w+)"/g)]
    .flatMap((m) => (m[1] ? [m[1]] : []))
    .sort();
}

test("the plugins' store list names every store hook", () => {
  expect(listed()).toEqual(stores());
});
