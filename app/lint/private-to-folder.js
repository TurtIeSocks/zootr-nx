// A folder's files are private to it. An import reaches a file of its own
// folder or of a folder above, or the index of a folder beside those, never
// into another folder. What several features use lives in `components/`.
import { ast, defineRule, registerDiagnostic } from "@biomejs/runtime/plugin";
import { collect, place, source } from "./lib/ast.js";

/** Folders and files under `src` that every file may import from. */
const OPEN = new Set([
  "bindings",
  "components",
  "lib",
  "stores",
  "styles",
  "test",
  "tree",
]);

const startsWith = (path, prefix) =>
  prefix.length <= path.length && prefix.every((part, i) => path[i] === part);

/** Where an import leads, as its parts under `src`, or undefined for a
 * package. */
function target(spec, dir) {
  if (spec.startsWith("@/")) return spec.slice(2).split("/");
  if (!spec.startsWith(".")) return undefined;
  const out = [...dir];
  for (const part of spec.split("/")) {
    if (part === "..") out.pop();
    else if (part !== ".") out.push(part);
  }
  return out;
}

export const privateToFolder = defineRule({
  query: ast("JS_MODULE"),
  run(module, ctx) {
    const { dir } = place(ctx.filePath);
    for (const node of collect(module, "JS_MODULE_SOURCE")) {
      const spec = source(node);
      const to = target(spec, dir);
      if (!to || to.length === 0 || OPEN.has(to[0])) continue;
      const last = to.at(-1) === "index" ? to.slice(0, -1) : to;
      if (startsWith(dir, last)) {
        registerDiagnostic(
          node,
          "error",
          `${spec} is this file's own folder's index, or one above it. Import the file itself: an index is for other folders.`,
        );
        continue;
      }
      // Its own folder's file, a file above, or the index of a folder
      // beside one of those.
      if (startsWith(dir, last.slice(0, -1))) continue;
      const shared = last.indexOf("shared");
      if (shared >= 0 && startsWith(dir, last.slice(0, shared))) continue;
      const owner = last.slice(0, -1).join("/");
      registerDiagnostic(
        node,
        "error",
        `${spec} is private to ${owner}/. Import what ${owner}/index.ts offers, or move the module to components/ if several features need it.`,
      );
    }
  },
});
