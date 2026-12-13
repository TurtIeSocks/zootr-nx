// `usePath` is for a path handed in, or for a component that uses both the
// value and its setter. A fixed path read alone is a selector, and one only
// written is `setPath` in the handler.
import { ast, defineRule, registerDiagnostic } from "@biomejs/runtime/plugin";
import {
  args,
  child,
  FN,
  hookCall,
  initOf,
  kids,
  reads,
  txt,
} from "./lib/ast.js";

/** A path that's the same on every call: a string, or a template with
 * nothing filled in. */
function fixedPath(arg) {
  if (!arg) return undefined;
  if (arg.kind === "JS_STRING_LITERAL_EXPRESSION") return txt(arg).slice(1, -1);
  if (arg.kind !== "JS_TEMPLATE_EXPRESSION") return undefined;
  const filled = (n) =>
    n.kind === "JS_TEMPLATE_ELEMENT" || kids(n).some((c) => filled(c));
  return filled(arg) ? undefined : txt(arg).slice(1, -1);
}

/** `a.0.b` as the selector's `s.a[0].b`. */
const selector = (path) =>
  `s${path
    .split(".")
    .map((part) => (/^\d+$/.test(part) ? `[${part}]` : `.${part}`))
    .join("")}`;

function check(scope, n) {
  if (n.kind === "JS_VARIABLE_DECLARATOR") {
    const hook = hookCall(initOf(n));
    const path =
      hook?.last === "usePath" ? fixedPath(args(hook.call)[0]) : undefined;
    const list = child(kids(n)[0], "JS_ARRAY_BINDING_PATTERN_ELEMENT_LIST");
    if (path !== undefined && list) {
      const [value, setter] = kids(list).map((element) => {
        const id = kids(element)[0];
        return id?.kind === "JS_IDENTIFIER_BINDING" ? txt(id) : undefined;
      });
      const read = !!value && reads(scope, value) > 0;
      const written = !!setter && reads(scope, setter) > 0;
      const store = hook.name.slice(0, -".usePath".length);
      if (read && !written)
        registerDiagnostic(
          hook.call,
          "error",
          `\`${value}\` is read and never set here, so usePath buys nothing. Use a selector: ${store}((s) => ${selector(path)}), with ?. where a parent can be missing.`,
        );
      if (written && !read)
        registerDiagnostic(
          hook.call,
          "error",
          `\`${setter}\` is the only half used, so nothing here needs the subscription. Call ${store}.setPath("${path}", …) in the handler.`,
        );
    }
  }
  const inner = FN.has(n.kind) ? n : scope;
  for (const c of n.children()) check(inner, c);
}

export const usePathForPairs = defineRule({
  query: ast("JS_MODULE"),
  run(module) {
    check(module, module);
  },
});
