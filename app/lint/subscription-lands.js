// A component subscribes to what its own root element or its own branching
// needs. A value that only reaches an element further in belongs to a
// component of that element, and one only a handler reads isn't subscribed
// to at all.
//
// Local state is held to the same: a value from `useState` or `useReducer`
// that only reaches one element belongs to a component of it. Its setter
// counts too, wherever it's called: state that one child writes and
// another reads meets at the component that holds both, which is its home.
//
// A component's own branching is what picks its root: `open ? <A /> : <B />`
// as the whole return, or as the root's only child. A branch that picks one
// child among several is that child's business, and belongs to a component
// of it.
import { ast, defineRule, registerDiagnostic } from "@biomejs/runtime/plugin";
import {
  attrName,
  attrValue,
  body,
  components,
  declaredBy,
  elementName,
  FN,
  hookCall,
  hooksOf,
  initOf,
  JSX,
  kids,
  PASS,
  params,
  txt,
} from "./lib/ast.js";

const WRAP = new Set(["JS_PARENTHESIZED_EXPRESSION", "JSX_TAG_EXPRESSION"]);
const BRANCH = new Set(["JS_CONDITIONAL_EXPRESSION", "JS_LOGICAL_EXPRESSION"]);

/** Whether a child is a branch that picks an element: `{open && <A />}`,
 * `{open ? <A /> : <B />}`. */
function picks(child) {
  if (child.kind !== "JSX_EXPRESSION_CHILD") return false;
  let inner = kids(child)[0];
  while (inner && WRAP.has(inner.kind)) inner = kids(inner)[0];
  if (!inner || !BRANCH.has(inner.kind)) return false;
  const holds = (n) =>
    JSX.has(n.kind) ||
    ((WRAP.has(n.kind) || BRANCH.has(n.kind)) && kids(n).slice(-2).some(holds));
  return kids(inner).slice(1).some(holds);
}

function check(component, report) {
  const { subs, carried, writes } = hooksOf(component.fn, true);
  for (const sub of subs) {
    sub.lands = [];
    // The root's children local state reaches, read or written.
    sub.meets = new Set();
  }
  const carry = (st, node) => {
    const name = txt(node);
    return st.hidden.has(name) ? undefined : carried.get(name);
  };
  const writer = (st, node) => {
    const name = txt(node);
    return st.hidden.has(name) ? undefined : writes.get(name);
  };

  function visit(n, st) {
    const k = n.kind;
    if (k === "JS_REFERENCE_IDENTIFIER") {
      // A setter called on the root lands there; called in a child, it
      // marks that child. One called outside the markup (an effect) marks
      // nothing: it moves with the state.
      for (const sub of writer(st, n) ?? []) {
        if (st.owner?.root) sub.lands.push("root");
        else if (st.top) sub.meets.add(st.top);
      }
      const found = carry(st, n);
      if (!found) return;
      const where = st.handler
        ? "handler"
        : st.owner
          ? st.owner.root
            ? "root"
            : st.owner.name
          : "control";
      for (const sub of found.subs) {
        // Local state can't be read with getState(): a handler on the root
        // that reads it needs it there.
        sub.lands.push(
          sub.state && where === "handler" && st.owner?.root ? "root" : where,
        );
        if (sub.state && st.top) sub.meets.add(st.top);
      }
      return;
    }
    if (k === "JSX_ATTRIBUTE" && /^on[A-Z]/.test(attrName(n))) {
      const value = attrValue(n);
      const handler =
        value &&
        (FN.has(value.kind) ||
          (value.kind === "JS_IDENTIFIER_EXPRESSION" &&
            (carried.get(txt(value))?.fn || writes.has(txt(value)))));
      if (handler) {
        for (const c of n.children()) visit(c, { ...st, handler: true });
        return;
      }
    }
    if (FN.has(k)) {
      const hidden = new Set([...st.hidden, ...params(n)]);
      for (const c of n.children())
        visit(c, { ...st, hidden, nested: true, chain: false });
      return;
    }
    if (k === "JS_RETURN_STATEMENT" && !st.nested) {
      for (const c of n.children()) visit(c, { ...st, chain: true });
      return;
    }
    if (st.chain && WRAP.has(k)) {
      for (const c of n.children()) visit(c, st);
      return;
    }
    if (st.chain && BRANCH.has(k)) {
      const [test, ...branches] = kids(n);
      if (test) visit(test, { ...st, chain: false });
      for (const c of branches) visit(c, st);
      return;
    }
    if (JSX.has(k)) {
      const owner = { root: st.chain, name: `<${elementName(n)}>` };
      for (const c of n.children()) {
        if (c.kind !== "JSX_CHILD_LIST" || !st.chain) {
          visit(c, { ...st, chain: false, owner });
          continue;
        }
        // A root's only child is root too: `<Tip><button /></Tip>`.
        const list = kids(c);
        const real = list.filter(
          (g) => !(g.kind === "JSX_TEXT" && txt(g) === ""),
        );
        const only = real.length === 1 && JSX.has(real[0].kind);
        // One child among several, picked by a branch: its own business.
        const slot = { root: false, name: `a child of <${elementName(n)}>` };
        for (const g of list) {
          const chain = only && JSX.has(g.kind);
          visit(g, {
            ...st,
            chain,
            owner: real.length > 1 && picks(g) ? slot : owner,
            top: chain ? undefined : g,
          });
        }
      }
      return;
    }
    for (const c of n.children()) visit(c, { ...st, chain: false });
  }

  const start = { nested: false, chain: false, owner: null, hidden: new Set() };
  const { statements, expression } = body(component.fn);
  if (expression) visit(expression, { ...start, chain: true });
  for (const statement of statements ?? []) {
    const declared = declaredBy(statement);
    if (declared.length === 0) visit(statement, start);
    // A hook's own arguments can read what an earlier one gave.
    for (const d of declared) {
      const init = initOf(d);
      const hook = hookCall(init);
      if (hook && !PASS.has(hook.last)) visit(init, start);
    }
  }

  for (const sub of subs) {
    if (sub.lands.length === 0) continue;
    if (sub.lands.some((l) => l === "root" || l === "control")) continue;
    // Local state two of the root's children share has no lower home.
    if (sub.meets.size > 1) continue;
    const names = sub.names.map((n) => `\`${n}\``).join(", ");
    const nested = [...new Set(sub.lands.filter((l) => l !== "handler"))];
    if (nested.length > 0)
      report(
        sub.node,
        `${names} only reaches ${nested.join(", ")}, not ${component.name}'s root element or its branching. Move this ${sub.state ? "state" : "subscription"} into a component of that element, so a change redraws that alone.`,
      );
    else if (sub.store)
      report(
        sub.node,
        `${names} is only read in a handler. Read it there with getState(), and drop the subscription.`,
      );
  }
}

export const subscriptionLands = defineRule({
  query: ast("JS_MODULE"),
  run(module) {
    for (const component of components(module))
      check(component, (node, message) =>
        registerDiagnostic(node, "error", message),
      );
  },
});
