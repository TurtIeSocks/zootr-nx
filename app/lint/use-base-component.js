// A combination of props written over and over has a base component: use
// it, so the combination is spelled once.
import { ast, defineRule, registerDiagnostic } from "@biomejs/runtime/plugin";
import { BASES } from "./base-components.js";
import {
  attrName,
  attrValue,
  child,
  elementName,
  kids,
  place,
  txt,
} from "./lib/ast.js";

/** An element's props written as plain strings. */
function strings(element) {
  const out = {};
  const list = child(element, "JSX_ATTRIBUTE_LIST");
  for (const attr of list ? kids(list) : []) {
    if (attr.kind !== "JSX_ATTRIBUTE") continue;
    const value = attrValue(attr);
    if (
      value?.kind === "JSX_STRING" ||
      value?.kind === "JS_STRING_LITERAL_EXPRESSION"
    )
      out[attrName(attr)] = txt(value).slice(1, -1);
  }
  return out;
}

function check(n, here) {
  if (
    n.kind === "JSX_OPENING_ELEMENT" ||
    n.kind === "JSX_SELF_CLOSING_ELEMENT"
  ) {
    const name = elementName(n);
    const props = strings(n);
    const row = BASES.find(
      (b) =>
        b.base === name &&
        b.from !== here &&
        Object.entries(b.when).every(([prop, value]) => props[prop] === value),
    );
    if (row) {
      const when = Object.entries(row.when)
        .map(([prop, value]) => `${prop}="${value}"`)
        .join(" ");
      registerDiagnostic(
        n,
        "error",
        `<${name} ${when}> has a base component. Use <${row.use}> from ${row.from}.`,
      );
    }
  }
  for (const c of n.children()) check(c, here);
}

export const useBaseComponent = defineRule({
  query: ast("JS_MODULE"),
  run(module, ctx) {
    const { dir, base } = place(ctx.filePath);
    check(module, `@/${[...dir, base].join("/")}`);
  },
});
