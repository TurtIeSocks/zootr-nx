// A hook that reads a store returns one value. Several values made from
// different subscriptions, behind one call, make whoever takes one redraw
// for the others' inputs, and `subscriptionLands` can't see which is which.
import { ast, defineRule, registerDiagnostic } from "@biomejs/runtime/plugin";
import {
  args,
  body,
  child,
  collect,
  FN,
  functions,
  hookCall,
  hooksOf,
  isHookName,
  kids,
  txt,
} from "./lib/ast.js";

const WRAP = new Set([
  "JS_PARENTHESIZED_EXPRESSION",
  "TS_AS_EXPRESSION",
  "TS_SATISFIES_EXPRESSION",
]);
const MEMBERS = {
  JS_OBJECT_EXPRESSION: "JS_OBJECT_MEMBER_LIST",
  JS_ARRAY_EXPRESSION: "JS_ARRAY_ELEMENT_LIST",
};

/** A function's own returns, not those of a function inside it. */
function returns(n, out = [], top = true) {
  if (!top && FN.has(n.kind)) return out;
  if (n.kind === "JS_RETURN_STATEMENT") out.push(n);
  for (const c of n.children()) returns(c, out, false);
  return out;
}

/** The values a function gives back. */
function given(fn) {
  const { expression } = body(fn);
  return expression ? [expression] : returns(fn).flatMap((r) => kids(r));
}

/** The object or array a returned value is, through `useMemo`, a cast or
 * parentheses. */
function literal(n) {
  if (!n) return undefined;
  if (WRAP.has(n.kind)) return literal(kids(n)[0]);
  if (hookCall(n)?.last === "useMemo") {
    const made = args(n)[0];
    return made && FN.has(made.kind) ? given(made).map(literal)[0] : undefined;
  }
  return n.kind in MEMBERS ? n : undefined;
}

export const hookReturnsOneValue = defineRule({
  query: ast("JS_MODULE"),
  run(module) {
    for (const hook of functions(module)) {
      if (!isHookName(hook.name)) continue;
      const { carried, madeFrom } = hooksOf(hook.fn);
      for (const value of given(hook.fn)) {
        const made = literal(value);
        const list = made && child(made, MEMBERS[made.kind]);
        if (!list) continue;
        // Each member's subscriptions, as a key. A function it gives back
        // (a setter, a toggle) is read on a click, so it isn't a value.
        const keys = new Set();
        for (const member of kids(list)) {
          const refs = collect(member, "JS_REFERENCE_IDENTIFIER");
          const own = collect(member, "JS_ARROW_FUNCTION_EXPRESSION").length;
          if (own > 0 || refs.some((r) => carried.get(txt(r))?.fn)) continue;
          const from = [...madeFrom(member)].map((sub) => txt(sub.node));
          if (from.length > 0) keys.add(from.sort().join("\n"));
        }
        if (keys.size < 2) continue;
        registerDiagnostic(
          value,
          "error",
          `${hook.name} gives back ${keys.size} values made from different subscriptions, so a component that takes one redraws for the others' inputs. Give each value its own hook, and each hook its own component.`,
        );
      }
    }
  },
});
