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

/** A `usePath` call on a fixed path: its store, as written, and the path. */
function fixedCall(call) {
  if (call?.kind !== "JS_CALL_EXPRESSION") return undefined;
  const store = txt(kids(call)[0]).match(/(\S+)\.usePath$/)?.[1];
  const path = store ? fixedPath(args(call)[0]) : undefined;
  return path === undefined ? undefined : { store, path };
}

const valueOnly = (node, what, { store, path }) =>
  registerDiagnostic(
    node,
    "error",
    `${what} is read and never set here, so usePath buys nothing. Use a selector: ${store}((s) => ${selector(path)}), with ?. where a parent can be missing.`,
  );

const setterOnly = (node, what, { store, path }) =>
  registerDiagnostic(
    node,
    "error",
    `${what} is the only half used, so nothing here needs the subscription. Call ${store}.setPath("${path}", …) in the handler.`,
  );

function check(scope, n) {
  if (n.kind === "JS_VARIABLE_DECLARATOR") {
    const call = hookCall(initOf(n))?.call;
    const fixed = fixedCall(call);
    const list = child(kids(n)[0], "JS_ARRAY_BINDING_PATTERN_ELEMENT_LIST");
    if (fixed && list) {
      const [value, setter] = kids(list).map((element) => {
        const id = kids(element)[0];
        return id?.kind === "JS_IDENTIFIER_BINDING" ? txt(id) : undefined;
      });
      const read = !!value && reads(scope, value) > 0;
      const written = !!setter && reads(scope, setter) > 0;
      if (read && !written) valueOnly(call, `\`${value}\``, fixed);
      if (written && !read) setterOnly(call, `\`${setter}\``, fixed);
    }
  }
  // `useX.usePath("a")[0]` takes one half by its place.
  if (n.kind === "JS_COMPUTED_MEMBER_EXPRESSION") {
    const [call, index] = kids(n);
    const fixed = fixedCall(call);
    if (fixed && index && txt(index) === "0") valueOnly(n, "The value", fixed);
    if (fixed && index && txt(index) === "1")
      setterOnly(n, "The setter", fixed);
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
