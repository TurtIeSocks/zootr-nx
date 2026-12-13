// Imports point down. The root files and the shell show the routes, a route
// shows features, a feature uses the plain components, and those use lib
// and the stores. Nothing imports from a layer above its own, and no route
// imports another: what two routes show lives in `features/`. A feature is
// reached through its index.
import { ast, defineRule, registerDiagnostic } from "@biomejs/runtime/plugin";
import { collect, layer, place, source, target } from "./lib/ast.js";

const NAMES = ["lib and the stores", "components/", "features/", "routes/"];

export const importsPointDown = defineRule({
  query: ast("JS_MODULE"),
  run(module, ctx) {
    const { dir } = place(ctx.filePath);
    const own = layer(dir[0] ?? "");
    for (const node of collect(module, "JS_MODULE_SOURCE")) {
      const spec = source(node);
      const to = target(spec, dir);
      if (!to || to.length === 0) continue;
      const error = (message) => registerDiagnostic(node, "error", message);
      const theirs = layer(to[0]);
      if (theirs > own)
        error(
          `${spec} is above this file: ${NAMES[own]} can't import from ${NAMES[theirs] ?? "the shell or the root"}. Move what both need down a layer.`,
        );
      else if (own === 3 && theirs === 3 && to[1] !== dir[1])
        error(
          `${spec} is another route's. A route never imports another route: what two routes show lives in features/.`,
        );
      else if (
        theirs === 2 &&
        to.length > 2 &&
        !(own === 2 && to[1] === dir[1])
      )
        error(
          `${spec} is private to features/${to[1]}/. Import what its index offers, from "@/features/${to[1]}".`,
        );
    }
  },
});
