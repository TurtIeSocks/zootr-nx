// A component that calls no hook, used once by a parent in the same file
// that calls none either, is that parent's markup under another name:
// splitting it saves no redraw. Reused components, list rows and `memo`
// wrappers stay.
import { ast, defineRule, registerDiagnostic } from "@biomejs/runtime/plugin";
import {
  collect,
  components,
  elementName,
  FN,
  ident,
  isHookName,
  kids,
  txt,
} from "./lib/ast.js";

/** Whether a function calls a hook anywhere in it. */
const callsHook = (fn) =>
  collect(fn, "JS_CALL_EXPRESSION").some((call) =>
    isHookName(ident(kids(call)[0]).split(".").pop() ?? ""),
  );

/** Where `name` is rendered under `n`, each with whether it sits in a
 * function inside the component (a `.map` row, a render prop). */
function renders(n, name, inFn, out = []) {
  const k = n.kind;
  if (
    (k === "JSX_OPENING_ELEMENT" || k === "JSX_SELF_CLOSING_ELEMENT") &&
    elementName(n) === name
  )
    out.push({ inFn });
  for (const c of n.children()) renders(c, name, inFn || FN.has(c.kind), out);
  return out;
}

export const inlineSingleUse = defineRule({
  query: ast("JS_MODULE"),
  run(module) {
    const all = components(module);
    for (const part of all) {
      if (part.exported || part.memo || callsHook(part.fn)) continue;
      // Used as a value (`icon={Part}`, a table of components) is reuse.
      const named = collect(module, "JS_REFERENCE_IDENTIFIER").filter(
        (r) => txt(r) === part.name,
      ).length;
      if (named > 0) continue;
      const uses = all.flatMap((parent) =>
        renders(parent.fn, part.name, false).map((use) => ({ ...use, parent })),
      );
      if (uses.length !== 1) continue;
      const [{ parent, inFn }] = uses;
      if (inFn || parent === part || callsHook(parent.fn)) continue;
      registerDiagnostic(
        part.at,
        "error",
        `${part.name} calls no hook and is used once, by ${parent.name}, which calls none either. Inline it there: the split saves no redraw.`,
      );
    }
  },
});
