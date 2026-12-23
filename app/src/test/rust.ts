import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

/** Every crate's folder, from the app folder tests run in. */
const CRATES = join(process.cwd(), "..", "crates");

/** Where `path` is under a crate's `src`. A module moves from crate to crate,
 * so each is looked in, and one of them has it. */
const find = (path: string) => {
  const found = readdirSync(CRATES)
    .map((name) => join(CRATES, name, "src", path))
    .filter((file) => existsSync(file));
  const [file] = found;
  if (!file || found.length > 1)
    throw new Error(`${found.length} crates have a src/${path}, not one`);
  return file;
};

/** A Rust source file, by its path in its crate's `src`, without its tests,
 * for tests that hold the app to what the Rust code does. */
export const rust = (path: string) =>
  readFileSync(find(path), "utf8").split("#[cfg(test)]")[0] ?? "";
