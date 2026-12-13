// A component subscribes to what its own root element or its own branching
// needs. A value that only reaches an element further in belongs to a
// component of that element, and one only a handler reads isn't subscribed
// to at all.
import { ast, defineRule, registerDiagnostic } from "@biomejs/runtime/plugin";
import {
  attrName,
  attrValue,
  body,
  bound,
  child,
  collect,
  components,
  declaredBy,
  elementName,
  FN,
  hookCall,
  initOf,
  JSX,
  kids,
  selectsStore,
  txt,
} from "./lib/ast.js";

/** React's own hooks: local state and effects, not subscriptions. */
const REACT = new Set([
  "use",
  "useActionState",
  "useContext",
  "useDeferredValue",
  "useEffect",
  "useId",
  "useImperativeHandle",
  "useInsertionEffect",
  "useLayoutEffect",
  "useOptimistic",
  "useReducer",
  "useRef",
  "useState",
  "useSyncExternalStore",
  "useTransition",
]);
/** Hooks whose result is what they read, passed through. */
const PASS = new Set(["useMemo", "useCallback"]);
const WRAP = new Set(["JS_PARENTHESIZED_EXPRESSION", "JSX_TAG_EXPRESSION"]);
const BRANCH = new Set(["JS_CONDITIONAL_EXPRESSION", "JS_LOGICAL_EXPRESSION"]);

/** The names a function's parameters bind, which hide the component's. */
function params(fn) {
  const list = child(fn, "JS_PARAMETERS");
  if (list) return bound(list);
  const only = kids(fn)[0];
  return only?.kind === "JS_IDENTIFIER_BINDING" ? [txt(only)] : [];
}

function check(component, report) {
  /** What each name of the component carries: the subscriptions it was made
   * from, and whether it's a function. */
  const carried = new Map();
  const subs = [];
  const carry = (st, node) => {
    const name = txt(node);
    return st.hidden.has(name) ? undefined : carried.get(name);
  };

  function visit(n, st) {
    const k = n.kind;
    if (k === "JS_REFERENCE_IDENTIFIER") {
      const found = carry(st, n);
      if (!found) return;
      const where = st.handler
        ? "handler"
        : st.owner
          ? st.owner.root
            ? "root"
            : st.owner.name
          : "control";
      for (const sub of found.subs) sub.lands.push(where);
      return;
    }
    if (k === "JSX_ATTRIBUTE" && /^on[A-Z]/.test(attrName(n))) {
      const value = attrValue(n);
      const handler =
        value &&
        (FN.has(value.kind) ||
          (value.kind === "JS_IDENTIFIER_EXPRESSION" &&
            carried.get(txt(value))?.fn));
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
        for (const g of list)
          visit(g, { ...st, chain: only && JSX.has(g.kind), owner });
      }
      return;
    }
    for (const c of n.children()) visit(c, { ...st, chain: false });
  }

  /** The subscriptions a value was made from. */
  function madeFrom(n) {
    const out = new Set();
    for (const ref of collect(n, "JS_REFERENCE_IDENTIFIER"))
      for (const sub of carried.get(txt(ref))?.subs ?? []) out.add(sub);
    return out;
  }

  const start = { nested: false, chain: false, owner: null, hidden: new Set() };
  const { statements, expression } = body(component.fn);
  if (expression) visit(expression, { ...start, chain: true });
  for (const statement of statements ?? []) {
    const declared = declaredBy(statement);
    if (declared.length === 0) {
      visit(statement, start);
      continue;
    }
    for (const d of declared) {
      const init = initOf(d);
      if (!init) continue;
      const hook = hookCall(init);
      let names = bound(kids(d)[0]);
      if (hook && !PASS.has(hook.last)) {
        visit(init, start);
        if (REACT.has(hook.last)) continue;
        // `usePath` gives the value, then its setter.
        if (hook.last === "usePath") names = names.slice(0, 1);
        const sub = {
          node: hook.call,
          names,
          store: selectsStore(hook),
          lands: [],
        };
        subs.push(sub);
        for (const name of names)
          carried.set(name, { subs: new Set([sub]), fn: false });
      } else {
        const from = madeFrom(init);
        const fn = FN.has(init.kind) || hook?.last === "useCallback";
        for (const name of names) {
          if (from.size > 0) carried.set(name, { subs: from, fn });
          else carried.delete(name);
        }
      }
    }
  }

  for (const sub of subs) {
    if (sub.lands.length === 0) continue;
    if (sub.lands.some((l) => l === "root" || l === "control")) continue;
    const names = sub.names.map((n) => `\`${n}\``).join(", ");
    const nested = [...new Set(sub.lands.filter((l) => l !== "handler"))];
    if (nested.length > 0)
      report(
        sub.node,
        `${names} only reaches ${nested.join(", ")}, not ${component.name}'s root element or its branching. Move this subscription into a component of that element, so a change redraws that alone.`,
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
