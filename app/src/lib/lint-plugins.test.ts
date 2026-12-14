import { spawnSync } from "node:child_process";
import {
  cpSync,
  existsSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, relative } from "node:path";
import { expect, test } from "vitest";

const APP = join(__dirname, "..", "..");
const LINT = join(APP, "lint");
const FIXTURES = join(LINT, "fixtures");

/** The rules with fixtures, each by its file: a `lint/<rule>.js` that
 * defines one, and a `lint/<rule>.grit` that carries a fix. */
const PLUGINS = new Map(
  readdirSync(LINT)
    .filter((f) => /\.(js|grit)$/.test(f))
    .filter((f) => /defineRule\(|fix_kind=/.test(read(join(LINT, f))))
    .map((f) => [f.replace(/\.\w+$/, ""), join(LINT, f)]),
);
const RULES = [...PLUGINS.keys()].sort();

/** A file's text. */
function read(file: string): string {
  return readFileSync(file, "utf8");
}

/** A config in a folder of its own that runs `rule` alone. */
function alone(rule: string): string {
  const config = join(mkdtempSync(join(tmpdir(), "lint-")), "biome.json");
  writeFileSync(
    config,
    JSON.stringify({
      linter: { rules: { preset: "none" } },
      plugins: [PLUGINS.get(rule)],
    }),
  );
  return config;
}

/** Biome's `lint` with `args`, run in `cwd`. */
function biome(cwd: string, args: string[]) {
  return spawnSync(
    join(APP, "node_modules", ".bin", "biome"),
    ["lint", ...args],
    {
      cwd,
      encoding: "utf8",
      shell: process.platform === "win32",
    },
  );
}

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
      read(file)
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
  const run = biome(dir, [
    `--config-path=${alone(rule)}`,
    "--reporter=json",
    "--max-diagnostics=none",
    "src",
  ]);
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

/** The rules whose fixtures hold a `fixed` folder: what `src` reads as once
 * the rule's own fix has run. */
const FIXERS = RULES.filter((rule) =>
  existsSync(join(FIXTURES, rule, "fixed")),
);

test.each(FIXERS)(
  "%s fixes its fixtures to their fixed copy, and a second run changes nothing",
  (rule) => {
    const fixed = join(FIXTURES, rule, "fixed");
    const config = alone(rule);
    const work = join(config, "..");
    cpSync(join(FIXTURES, rule, "src"), join(work, "src"), { recursive: true });
    const now = () =>
      files(join(work, "src")).map((f) => [relative(work, f), read(f)]);
    const want = files(fixed).map((f) => [
      join("src", relative(fixed, f)),
      read(f),
    ]);
    biome(work, ["--write", "src"]);
    expect(now()).toEqual(want);
    biome(work, ["--write", "src"]);
    expect(now()).toEqual(want);
  },
);
