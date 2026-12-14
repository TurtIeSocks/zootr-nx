// A folder's files are private to it. An import reaches a file of its own
// folder or of a folder above, the index of a folder beside those, or a
// feature's index, never into another folder. What several routes show
// lives in `features/`, and plain pieces in `components/`. The root files
// and the shell sit above the routes: they reach a route by its folder.
import { ast, defineRule, registerDiagnostic } from "@biomejs/runtime/plugin";
import { collect, layer, place, source, target } from "./lib/ast.js";

const startsWith = (path, prefix) =>
  prefix.length <= path.length && prefix.every((part, i) => path[i] === part);

export const privateToFolder = defineRule({
  query: ast("JS_MODULE"),
  run(module, ctx) {
    const { dir } = place(ctx.filePath);
    for (const node of collect(module, "JS_MODULE_SOURCE")) {
      const spec = source(node);
      const to = target(spec, dir);
      // The plain layers have no folders of their own to keep.
      if (!to || to.length === 0 || layer(to[0]) < 2) continue;
      // A feature's index, from anywhere.
      if (to[0] === "features" && to.length === 2) continue;
      // The frame reaches a route by its own folder, `routes/<x>` or
      // `routes/pop-out/<x>`, never inside it: the rule can't tell a folder
      // from a file, and the tree test holds those imports to an index.
      if (
        to[0] === "routes" &&
        (dir.length === 0 || dir[0] === "shell") &&
        (to.length === 2 || (to[1] === "pop-out" && to.length === 3))
      )
        continue;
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
        `${spec} is private to ${owner}/. Import what ${owner}/index.ts offers. What several routes show lives in features/, and a plain piece in components/.`,
      );
    }
  },
});
