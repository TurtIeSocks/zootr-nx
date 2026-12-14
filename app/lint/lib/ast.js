// Helpers the lint plugins share: walking Biome's syntax tree, and finding a
// module's components, hooks and exports.

export const kids = (n) => [...n.children()];
export const child = (n, kind) => kids(n).find((c) => c.kind === kind);
export const txt = (n) => n.text.trim();

/** The dotted name a node's text ends with (`useUi.usePath`), without any
 * comment the node's text starts with. */
export const ident = (n) => txt(n).match(/[\w$.]+$/)?.[0] ?? "";

export const FN = new Set([
  "JS_FUNCTION_DECLARATION",
  "JS_FUNCTION_EXPRESSION",
  "JS_ARROW_FUNCTION_EXPRESSION",
  "JS_METHOD_OBJECT_MEMBER",
]);
export const JSX = new Set([
  "JSX_ELEMENT",
  "JSX_SELF_CLOSING_ELEMENT",
  "JSX_FRAGMENT",
]);

/** Every node of `kind` under `n`, `n` included. */
export function collect(n, kind, out = []) {
  if (n.kind === kind) out.push(n);
  for (const c of n.children()) collect(c, kind, out);
  return out;
}

/** A component's name: capitalized, and not an all-caps constant. */
export const isComponentName = (name) =>
  /^[A-Z]/.test(name) && /[a-z]/.test(name);
export const isHookName = (name) => /^use[A-Z0-9]/.test(name);

/** `actors-tab` as `ActorsTab`. */
export const pascal = (file) =>
  file
    .split(/[-_.]/)
    .filter(Boolean)
    .map((w) => w[0].toUpperCase() + w.slice(1))
    .join("");

/** A file's path under `src`, as its folders and its name without the
 * extension: `src/routes/dev/header/age-picker.tsx` is
 * `{ dir: ["routes", "dev", "header"], base: "age-picker", ext: "tsx" }`. */
export function place(filePath) {
  const path = String(filePath).replaceAll("\\", "/");
  const at = path.lastIndexOf("/src/");
  const rel = at >= 0 ? path.slice(at + 5) : path.replace(/^src\//, "");
  const parts = rel.split("/");
  const file = parts.pop() ?? "";
  const dot = file.indexOf(".");
  return {
    dir: parts,
    base: dot < 0 ? file : file.slice(0, dot),
    ext: dot < 0 ? "" : file.slice(dot + 1),
  };
}

/** Where an import leads, as its parts under `src`, or undefined for a
 * package. `dir` is the importing file's folder. */
export function target(spec, dir) {
  if (spec.startsWith("@/")) return spec.slice(2).split("/");
  if (!spec.startsWith(".")) return undefined;
  const out = [...dir];
  for (const part of spec.split("/")) {
    if (part === "..") out.pop();
    else if (part !== ".") out.push(part);
  }
  return out;
}

/** How high a top folder sits: a file imports from its own layer or one
 * below. The root files and the shell are on top, then the routes, then
 * the features they show, then the plain components, then the rest (lib,
 * stores, bindings, styles). */
export const layer = (top) =>
  ({ routes: 3, features: 2, components: 1 })[top] ?? (BOTTOM.has(top) ? 0 : 4);
const BOTTOM = new Set(["bindings", "lib", "stores", "styles", "test", "tree"]);

/** The declarators a variable statement declares itself, not those of a
 * function inside it. */
function declarators(n, out = []) {
  if (n.kind === "JS_VARIABLE_DECLARATOR") {
    out.push(n);
    return out;
  }
  if (FN.has(n.kind)) return out;
  for (const c of n.children()) declarators(c, out);
  return out;
}

/** A declarator's value. */
export function initOf(declarator) {
  const clause = child(declarator, "JS_INITIALIZER_CLAUSE");
  return clause ? kids(clause)[0] : undefined;
}

/** A call's arguments. */
export function args(call) {
  const list = child(call, "JS_CALL_ARGUMENTS");
  const inner = list && child(list, "JS_CALL_ARGUMENT_LIST");
  return inner ? kids(inner) : [];
}

const WRAPPERS = new Set([
  "memo",
  "React.memo",
  "forwardRef",
  "React.forwardRef",
]);

/** The function a declarator's value is, through `memo(...)`. */
function functionOf(init) {
  if (!init) return {};
  if (FN.has(init.kind)) return { fn: init, memo: false };
  if (
    init.kind === "JS_CALL_EXPRESSION" &&
    WRAPPERS.has(ident(kids(init)[0]))
  ) {
    const inner = functionOf(args(init)[0]);
    return inner.fn ? { fn: inner.fn, memo: true } : {};
  }
  return {};
}

/** What a module's top level declares, in file order: each function with its
 * name, where it's named, and whether it's exported or wrapped in `memo`. */
export function functions(module) {
  const out = [];
  const list = child(module, "JS_MODULE_ITEM_LIST");
  if (!list) return out;
  for (const item of kids(list)) {
    let node = item;
    const exported = item.kind === "JS_EXPORT";
    if (exported) node = kids(item).find((c) => c.kind !== "JS_DECORATOR_LIST");
    if (!node) continue;
    if (node.kind === "JS_EXPORT_DEFAULT_DECLARATION_CLAUSE")
      node = kids(node)[0] ?? node;
    if (FN.has(node.kind) || node.kind.startsWith("JS_FUNCTION_")) {
      const at = child(node, "JS_IDENTIFIER_BINDING");
      if (at) out.push({ name: txt(at), at, fn: node, exported, memo: false });
      continue;
    }
    for (const d of declarators(node)) {
      const at = kids(d)[0];
      if (at?.kind !== "JS_IDENTIFIER_BINDING") continue;
      const { fn, memo } = functionOf(initOf(d));
      if (fn) out.push({ name: txt(at), at, fn, exported, memo });
    }
  }
  return out;
}

export const components = (module) =>
  functions(module).filter((f) => isComponentName(f.name));

const TYPES = new Set([
  "TS_INTERFACE_DECLARATION",
  "TS_TYPE_ALIAS_DECLARATION",
  "TS_ENUM_DECLARATION",
  "TS_DECLARE_STATEMENT",
]);
const startsWithType = (n) => /^type[\s{]/.test(txt(n));

/** A module specifier without its quotes. */
export const source = (n) => txt(n).slice(1, -1);

/** What a module exports, in file order: each name, its node, whether it's a
 * type, and for a re-export the module it comes from (`star` for
 * `export *`). */
export function exportsOf(module) {
  const out = [];
  const list = child(module, "JS_MODULE_ITEM_LIST");
  if (!list) return out;
  for (const item of kids(list)) {
    if (item.kind !== "JS_EXPORT") continue;
    const node = kids(item).find((c) => c.kind !== "JS_DECORATOR_LIST");
    if (!node) continue;
    const k = node.kind;
    if (TYPES.has(k)) {
      out.push({ name: ident(kids(node)[0] ?? node), node, type: true });
    } else if (k === "JS_EXPORT_FROM_CLAUSE") {
      const from = child(node, "JS_MODULE_SOURCE");
      out.push({
        name: "*",
        node: item,
        star: true,
        from: from && source(from),
      });
    } else if (
      k === "JS_EXPORT_NAMED_FROM_CLAUSE" ||
      k === "JS_EXPORT_NAMED_CLAUSE"
    ) {
      const src = child(node, "JS_MODULE_SOURCE");
      const from = src ? source(src) : undefined;
      const allTypes = startsWithType(node);
      for (const spec of kids(node).flatMap((c) =>
        c.kind.endsWith("_SPECIFIER_LIST") ? kids(c) : [],
      )) {
        out.push({
          name: ident(spec),
          node: spec,
          type: allTypes || startsWithType(spec),
          from,
        });
      }
    } else if (k.startsWith("JS_EXPORT_DEFAULT")) {
      out.push({ name: "default", node: item });
    } else {
      const at = child(node, "JS_IDENTIFIER_BINDING");
      if (at) out.push({ name: txt(at), node: at });
      else
        for (const d of declarators(node)) {
          const id = kids(d)[0];
          if (id?.kind === "JS_IDENTIFIER_BINDING")
            out.push({ name: txt(id), node: id });
        }
    }
  }
  return out;
}

/** The hook a declarator's value calls (`useDev`, `useUi.usePath`), through
 * a `??` or `||` fallback. */
export function hookCall(init) {
  if (!init) return undefined;
  if (init.kind === "JS_LOGICAL_EXPRESSION") return hookCall(kids(init)[0]);
  if (init.kind !== "JS_CALL_EXPRESSION") return undefined;
  const name = ident(kids(init)[0]);
  const last = name.split(".").pop() ?? "";
  if (!isHookName(last)) return undefined;
  return { call: init, name, last };
}

/** Whether a hook call selects straight from a store: `useX(selector)` or
 * `useX.usePath(path)`. A custom hook's result is its own business. */
export function selectsStore(hook) {
  if (hook.last === "usePath") return true;
  if (hook.name.includes(".")) return false;
  const first = args(hook.call)[0];
  return !!first && FN.has(first.kind);
}

/** The names a binding pattern binds. */
export const bound = (pattern) =>
  collect(pattern, "JS_IDENTIFIER_BINDING").map(txt);

/** A function's statements, or its one expression when it has no block. */
export function body(fn) {
  const block = child(fn, "JS_FUNCTION_BODY");
  if (!block) return { expression: kids(fn).at(-1) };
  const list = child(block, "JS_STATEMENT_LIST");
  return { statements: list ? kids(list) : [] };
}

/** The declarators a statement declares itself. */
export const declaredBy = (statement) =>
  statement.kind === "JS_VARIABLE_STATEMENT" ? declarators(statement) : [];

/** A JSX element's name: `Button`, `div`, or `<>` for a fragment. */
export function elementName(el) {
  if (el.kind === "JSX_FRAGMENT") return "<>";
  const open = el.kind === "JSX_ELEMENT" ? kids(el)[0] : el;
  const name = kids(open)[0];
  return name ? ident(name) : "";
}

/** A JSX attribute's name. */
export const attrName = (attr) => {
  const name = kids(attr)[0];
  return name ? txt(name) : "";
};

/** A JSX attribute's value: the string, or the expression in its braces. */
export function attrValue(attr) {
  const clause = child(attr, "JSX_ATTRIBUTE_INITIALIZER_CLAUSE");
  const value = clause && kids(clause)[0];
  if (!value) return undefined;
  return value.kind === "JSX_EXPRESSION_ATTRIBUTE_VALUE"
    ? kids(value)[0]
    : value;
}

/** How many times `name` is read under `n`. */
export const reads = (n, name) =>
  collect(n, "JS_REFERENCE_IDENTIFIER").filter((r) => txt(r) === name).length;

/** React's own hooks: local state and effects, not subscriptions. */
export const REACT = new Set([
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
/** React's hooks that hold a value a component draws from. */
const STATE = new Set(["useState", "useReducer"]);
/** Hooks whose result is what they read, passed through. */
export const PASS = new Set(["useMemo", "useCallback"]);

/** The names a function's parameters bind. */
export function params(fn) {
  const list = child(fn, "JS_PARAMETERS");
  if (list) return bound(list);
  const only = kids(fn)[0];
  return only?.kind === "JS_IDENTIFIER_BINDING" ? [txt(only)] : [];
}

/** The hooks a function calls itself, not those of a function inside it. */
export function hookCalls(n, out = [], top = true) {
  if (!top && FN.has(n.kind)) return out;
  const hook = hookCall(n);
  if (hook) out.push(hook);
  for (const c of n.children()) hookCalls(c, out, false);
  return out;
}

/** What a function's own statements bind from hooks. `subs`: each
 * subscription (a store selector, or a custom hook's result) with the names
 * it binds. `carried`: for each name, the subscriptions its value was made
 * from, and whether it's a function. `madeFrom`: the subscriptions a node's
 * names were made from. With `local`, a value from `useState` or
 * `useReducer` is a subscription too, and `writes` maps its setter, and
 * each name made from the setter, to the state it writes. */
export function hooksOf(fn, local = false) {
  const carried = new Map();
  const writes = new Map();
  const subs = [];
  const writtenBy = (n) => {
    const out = new Set();
    for (const ref of collect(n, "JS_REFERENCE_IDENTIFIER"))
      for (const sub of writes.get(txt(ref)) ?? []) out.add(sub);
    return out;
  };
  const madeFrom = (n) => {
    const out = new Set();
    for (const ref of collect(n, "JS_REFERENCE_IDENTIFIER"))
      for (const sub of carried.get(txt(ref))?.subs ?? []) out.add(sub);
    return out;
  };
  for (const statement of body(fn).statements ?? []) {
    for (const d of declaredBy(statement)) {
      const init = initOf(d);
      if (!init) continue;
      const hook = hookCall(init);
      let names = bound(kids(d)[0]);
      if (hook && !PASS.has(hook.last)) {
        const state = local && STATE.has(hook.last);
        if (REACT.has(hook.last) && !state) continue;
        // `usePath` and local state give the value, then its setter.
        const setter = state ? names[1] : undefined;
        if (hook.last === "usePath" || state) names = names.slice(0, 1);
        const sub = {
          node: hook.call,
          names,
          store: !state && selectsStore(hook),
          state,
        };
        subs.push(sub);
        for (const name of names)
          carried.set(name, { subs: new Set([sub]), fn: false });
        if (setter) writes.set(setter, new Set([sub]));
      } else {
        const from = madeFrom(init);
        const wrote = writtenBy(init);
        for (const name of names)
          if (wrote.size > 0) writes.set(name, wrote);
          else writes.delete(name);
        const isFn = FN.has(init.kind) || hook?.last === "useCallback";
        for (const name of names) {
          if (from.size > 0) carried.set(name, { subs: from, fn: isFn });
          else carried.delete(name);
        }
      }
    }
  }
  return { subs, carried, madeFrom, writes };
}
