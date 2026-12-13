// A `.tsx` exports one component, named for its file and first in it. A
// shared file (`<folder>-shared.tsx`, or anything under a `shared/` folder)
// may export up to ten.
import { ast, defineRule, registerDiagnostic } from "@biomejs/runtime/plugin";
import { components, pascal, place } from "./lib/ast.js";

/** The most components a shared file exports. */
const SHARED_MAX = 10;

export const oneExportPerFile = defineRule({
  query: ast("JS_MODULE"),
  run(module, ctx) {
    const { dir, base, ext } = place(ctx.filePath);
    if (!ext.endsWith("tsx") || dir[0] === "components") return;
    const all = components(module);
    const exported = all.filter((c) => c.exported);
    const error = (node, message) => registerDiagnostic(node, "error", message);

    if (dir.includes("shared") || base.endsWith("-shared")) {
      for (const extra of exported.slice(SHARED_MAX))
        error(
          extra.at,
          `A shared file exports at most ${SHARED_MAX} components. Split it into a shared/ folder of grouped files.`,
        );
      return;
    }

    const [first, ...rest] = exported;
    if (!first) return;
    for (const extra of rest)
      error(
        extra.at,
        `${extra.name} is this file's second exported component. Give it a file of its own, or move it to a shared/ folder if several files use it.`,
      );
    const wanted = pascal(base);
    if (first.name !== wanted)
      error(
        first.at,
        `${first.name} isn't named for its file. Name the component ${wanted}, or the file for the component.`,
      );
    for (const above of all.slice(0, all.indexOf(first)))
      error(
        above.at,
        `${above.name} comes before ${first.name}, the component this file exports. Move it below.`,
      );
  },
});
