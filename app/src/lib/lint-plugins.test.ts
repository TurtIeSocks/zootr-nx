import { spawnSync } from "node:child_process";
import { mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, relative } from "node:path";
import { expect, test } from "vitest";

const APP = join(__dirname, "..", "..");
const LINT = join(APP, "lint");
const FIXTURES = join(LINT, "fixtures");

/** The plugin rules: each `lint/<rule>.js` that defines one. */
const RULES = readdirSync(LINT)
  .filter((f) => f.endsWith(".js"))
  .filter((f) => readFileSync(join(LINT, f), "utf8").includes("defineRule("))
  .map((f) => f.slice(0, -".js".length))
  .sort();

/** Every file under `dir`. */
function files(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? files(join(dir, e.name)) : [join(dir, e.name)],
  );
}

/** A fixture's lines marked `expect-error`, as `path:line`. */
function marked(dir: string): string[] {
  return files(join(dir, "src"))
    .flatMap((file) =>
      readFileSync(file, "utf8")
        .split("\n")
        .flatMap((line, i) =>
          line.includes("expect-error")
            ? [`${relative(dir, file).replaceAll("\\", "/")}:${i + 1}`]
            : [],
        ),
    )
    .sort();
}

interface Finding {
  location: { path: string; start: { line: number } };
}

/** The lines `rule` reports in its fixtures, run alone, as `path:line`. */
function reported(rule: string, dir: string): string[] {
  const config = join(mkdtempSync(join(tmpdir(), "lint-")), "biome.json");
  writeFileSync(
    config,
    JSON.stringify({
      linter: { rules: { preset: "none" } },
      plugins: [join(LINT, `${rule}.js`)],
    }),
  );
  const run = spawnSync(
    join(APP, "node_modules", ".bin", "biome"),
    [
      "lint",
      `--config-path=${config}`,
      "--reporter=json",
      "--max-diagnostics=none",
      "src",
    ],
    { cwd: dir, encoding: "utf8", shell: process.platform === "win32" },
  );
  const { diagnostics } = JSON.parse(run.stdout) as { diagnostics: Finding[] };
  return diagnostics
    .map(
      (d) =>
        `${d.location.path.replaceAll("\\", "/")}:${d.location.start.line}`,
    )
    .sort();
}

test("every plugin rule has fixtures, and every fixture a rule", () => {
  expect(readdirSync(FIXTURES).sort()).toEqual(RULES);
});

test.each(RULES)(
  "%s reports its fixtures' marked lines and no others",
  (rule) => {
    const dir = join(FIXTURES, rule);
    expect(reported(rule, dir)).toEqual(marked(dir));
  },
);
