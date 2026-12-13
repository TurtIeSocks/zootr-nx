// Select the raw value, not the object around it: a value selected from a
// store and only ever read through its fields redraws for every other field
// too.
import { ast, defineRule, registerDiagnostic } from "@biomejs/runtime/plugin";
import {
  args,
  attrName,
  attrValue,
  body,
  bound,
  child,
  declaredBy,
  elementName,
  functions,
  hookCall,
  ident,
  initOf,
  isComponentName,
  isHookName,
  kids,
  selectsStore,
  txt,
} from "./lib/ast.js";

const MEMBER = new Set([
  "JS_STATIC_MEMBER_EXPRESSION",
  "JS_COMPUTED_MEMBER_EXPRESSION",
]);
const isNamed = (n, name) =>
  n?.kind === "JS_IDENTIFIER_EXPRESSION" && ident(n) === name;

/** How a function reads the prop `prop`: as `uses` reports, or undefined
 * when it can't be followed. */
function propUses(fn, prop) {
  const list = child(fn, "JS_PARAMETERS");
  const pattern = list && collectFirst(list, "JS_OBJECT_BINDING_PATTERN");
  const props =
    pattern && child(pattern, "JS_OBJECT_BINDING_PATTERN_PROPERTY_LIST");
  if (!props) return undefined;
  for (const p of kids(props)) {
    const [first, second] = kids(p);
    if (!first || txt(first) !== prop) continue;
    // `{ row: { near } }` reads the prop through its fields alone.
    if (second?.kind === "JS_OBJECT_BINDING_PATTERN")
      return { whole: 0, fields: new Set(bound(second)) };
    const local = second?.kind === "JS_IDENTIFIER_BINDING" ? txt(second) : prop;
    return uses(fn, local, new Map());
  }
  return undefined;
}

function collectFirst(n, kind) {
  if (n.kind === kind) return n;
  for (const c of n.children()) {
    const found = collectFirst(c, kind);
    if (found) return found;
  }
  return undefined;
}

/** How `name` is read under `root`: whole (a truth test, an argument, a
 * method call) and through which fields. A prop of a component in `local`
 * is followed one step into it. */
function uses(root, name, local) {
  const found = { whole: 0, fields: new Set() };
  const walk = (n, callee, element) => {
    const k = n.kind;
    if (MEMBER.has(k)) {
      const [object, ...rest] = kids(n);
      if (isNamed(object, name)) {
        if (k === "JS_COMPUTED_MEMBER_EXPRESSION") {
          // `list[i]` walks the list. `list[0]` and `map["key"]` read one field.
          const index = rest[0];
          if (index && /LITERAL_EXPRESSION$/.test(index.kind))
            found.fields.add(`[${txt(index)}]`);
          else found.whole++;
        } else {
          const field = rest[0] ? ident(rest[0]) : "";
          if (callee || field === "length") found.whole++;
          else found.fields.add(field);
        }
        for (const c of rest) walk(c, false, element);
        return;
      }
    }
    if (k === "JS_CALL_EXPRESSION") {
      const [called, ...rest] = kids(n);
      if (called) walk(called, true, element);
      // A hook's list of what it depends on reads nothing.
      const deps = isHookName(ident(called).split(".").pop() ?? "")
        ? args(n).findLast((a) => a.kind === "JS_ARRAY_EXPRESSION")
        : undefined;
      const skip = deps ? txt(deps) : undefined;
      const inner = (c) => {
        if (
          skip !== undefined &&
          c.kind === "JS_ARRAY_EXPRESSION" &&
          txt(c) === skip
        )
          return;
        if (
          c.kind === "JS_CALL_ARGUMENTS" ||
          c.kind === "JS_CALL_ARGUMENT_LIST"
        )
          for (const g of c.children()) inner(g);
        else walk(c, false, element);
      };
      for (const c of rest) inner(c);
      return;
    }
    if (k === "JS_VARIABLE_DECLARATOR") {
      const pattern = kids(n)[0];
      if (
        pattern?.kind === "JS_OBJECT_BINDING_PATTERN" &&
        isNamed(initOf(n), name)
      ) {
        for (const field of bound(pattern)) found.fields.add(field);
        return;
      }
    }
    if (k === "JSX_ATTRIBUTE" && isNamed(attrValue(n), name)) {
      const into = local.get(element);
      const inside = into && propUses(into, attrName(n));
      if (inside && inside.whole === 0 && inside.fields.size > 0)
        for (const field of inside.fields) found.fields.add(field);
      else found.whole++;
      return;
    }
    if (k === "JS_REFERENCE_IDENTIFIER" && txt(n) === name) {
      found.whole++;
      return;
    }
    const inside =
      k === "JSX_OPENING_ELEMENT" || k === "JSX_SELF_CLOSING_ELEMENT"
        ? elementName(n)
        : element;
    for (const c of n.children()) walk(c, false, inside);
  };
  walk(root, false, undefined);
  return found;
}

export const selectRawValue = defineRule({
  query: ast("JS_MODULE"),
  run(module) {
    const all = functions(module);
    const local = new Map(
      all.filter((f) => isComponentName(f.name)).map((f) => [f.name, f.fn]),
    );
    for (const { name, fn } of all) {
      if (!isComponentName(name) && !isHookName(name)) continue;
      for (const statement of body(fn).statements ?? []) {
        for (const d of declaredBy(statement)) {
          const hook = hookCall(initOf(d));
          if (!hook || !selectsStore(hook)) continue;
          let pattern = kids(d)[0];
          if (hook.last === "usePath") {
            const list = child(
              pattern,
              "JS_ARRAY_BINDING_PATTERN_ELEMENT_LIST",
            );
            const first = list && kids(list)[0];
            pattern = first && kids(first)[0];
          }
          if (!pattern) continue;
          let fields;
          let value = "it";
          if (pattern.kind === "JS_OBJECT_BINDING_PATTERN") {
            fields = bound(pattern);
          } else if (pattern.kind === "JS_IDENTIFIER_BINDING") {
            value = `\`${txt(pattern)}\``;
            const found = uses(fn, txt(pattern), local);
            if (found.whole === 0) fields = [...found.fields];
          }
          if (!fields || fields.length === 0) continue;
          registerDiagnostic(
            hook.call,
            "error",
            `${value} is only read through its fields (${fields.join(", ")}). Select each field on its own, so a change to the rest of the object redraws nothing here.`,
          );
        }
      }
    }
  },
});
