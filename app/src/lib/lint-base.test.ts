import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "vitest";

const SRC = join(__dirname, "..");
const BUTTONS = join(SRC, "components", "buttons");
const TABLE = join(SRC, "..", "lint", "base-components.js");

/** The base components `src/components/buttons/` exports, as
 * `module#Name`. */
function exported(): string[] {
  return readdirSync(BUTTONS)
    .filter((f) => f.endsWith(".tsx") && !f.endsWith(".test.tsx"))
    .flatMap((f) =>
      [
        ...readFileSync(join(BUTTONS, f), "utf8").matchAll(
          /export (?:function|const) ([A-Z]\w+)/g,
        ),
      ].map(
        (m) => `@/components/buttons/${f.slice(0, -".tsx".length)}#${m[1]}`,
      ),
    )
    .sort();
}

/** The base components the lint table sends code to, the same way. */
function listed(): string[] {
  const table = readFileSync(TABLE, "utf8");
  return [...table.matchAll(/use:\s*"(\w+)",\s*from:\s*"([^"]+)"/g)]
    .map((m) => `${m[2]}#${m[1]}`)
    .sort();
}

test("the base component lint table names every base button", () => {
  expect(listed()).toEqual(exported());
});
