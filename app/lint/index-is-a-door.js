// An `index.ts` is a folder's door: it re-exports, by name, what the folder
// offers the rest of the app. At most one component, named for the folder.
// A feature is what several routes show, so its door offers any number, and
// so does the shell, the frame around the routes. The bottom layers (`lib`,
// `stores`) keep no folders, so an index there is only a file.
import { ast, defineRule, registerDiagnostic } from "@biomejs/runtime/plugin";
import {
  child,
  exportsOf,
  isComponentName,
  kids,
  layer,
  pascal,
  place,
} from "./lib/ast.js";

export const indexIsADoor = defineRule({
  query: ast("JS_MODULE"),
  run(module, ctx) {
    const { dir, base } = place(ctx.filePath);
    if (base !== "index" || layer(dir[0]) === 0) return;
    const error = (node, message) => registerDiagnostic(node, "error", message);
    const list = child(module, "JS_MODULE_ITEM_LIST");
    for (const item of list ? kids(list) : [])
      if (item.kind !== "JS_EXPORT")
        error(item, "An index only re-exports. Put code in a file of its own.");

    const folder = dir.at(-1) ?? "";
    const wanted = pascal(folder);
    const offered = [];
    for (const e of exportsOf(module)) {
      if (e.star) error(e.node, "Name what this folder offers: no `export *`.");
      else if (!e.from || !/^\.\/[^/]+$/.test(e.from))
        error(
          e.node,
          "An index re-exports from the files of its own folder (`./file`).",
        );
      else if (!e.type && isComponentName(e.name)) offered.push(e);
    }
    if (dir[0] === "features" && dir.length === 2) return;
    if (dir.length === 1 && dir[0] === "shell") return;
    const own = offered.find((e) => e.name === wanted);
    for (const e of offered) {
      if (e === own) continue;
      error(
        e.node,
        own || e !== offered[0]
          ? `${folder}/ offers one component, ${own?.name ?? offered[0].name}. ${e.name} is another folder's, or belongs in features/ or components/.`
          : `${e.name} isn't named for its folder. ${folder}/ offers ${wanted}.`,
      );
    }
  },
});
