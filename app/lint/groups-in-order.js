// A component or a hook reads in groups, in one order: store subscriptions,
// any other hook, useState, useReducer, local variables, useCallback,
// useMemo, useEffect, then the returns. `stand-apart.grit` spaces the groups.
// This rule holds their order.
//
// A statement is out of place when a later group stands above it and
// nothing it reads is declared in between: then it can move up, and it's
// reported. One that reads a local above it stays below that local.
//
// Order is held within a run of declarations and hook calls. Anything else
// (an early return, an `if`, an assignment) ends the run: what follows a
// return may lean on what it ruled out, so it never moves across one.
import { ast, defineRule, registerDiagnostic } from "@biomejs/runtime/plugin";
import {
  body,
  bound,
  child,
  collect,
  declaredBy,
  functions,
  isComponentName,
  isHookName,
  kids,
  txt,
} from "./lib/ast.js";
import { STORES } from "./lib/stores.js";

const GROUPS = [
  "A store subscription",
  "A hook",
  "useState",
  "useReducer",
  "A local variable",
  "useCallback",
  "useMemo",
  "useEffect",
];
const LOCAL = 4;
const REACT = new Map([
  ["useState", 2],
  ["useReducer", 3],
  ["useCallback", 5],
  ["useMemo", 6],
  ["useEffect", 7],
  ["useLayoutEffect", 7],
  ["useInsertionEffect", 7],
]);

// The hook a statement calls first, read from its text as
// `stand-apart.grit` reads it, so the two rules sort a statement alike.
const DECLARED = /^(?:const|let)\s[^=]*=\s*(use(?:[A-Z]\w*)?)\b/;
const CALLED = /^(use(?:[A-Z]\w*)?)\b/;

/** The group a hook is in. */
const ofHook = (name) =>
  REACT.get(name) ?? (STORES.has(name) || name === "usePath" ? 0 : 1);

/** A statement's group, or nothing for one that ends a run. */
function group(statement) {
  const text = txt(statement);
  if (statement.kind === "JS_VARIABLE_STATEMENT") {
    const hook = text.match(DECLARED)?.[1];
    return hook ? ofHook(hook) : LOCAL;
  }
  if (statement.kind === "JS_EXPRESSION_STATEMENT") {
    const hook = text.match(CALLED)?.[1];
    return hook ? ofHook(hook) : undefined;
  }
  return statement.kind === "JS_FUNCTION_DECLARATION" ? LOCAL : undefined;
}

/** The names a statement declares. */
function declares(statement) {
  if (statement.kind === "JS_FUNCTION_DECLARATION") {
    const at = child(statement, "JS_IDENTIFIER_BINDING");
    return at ? [txt(at)] : [];
  }
  return declaredBy(statement).flatMap((d) => {
    const pattern = kids(d)[0];
    return pattern ? bound(pattern) : [];
  });
}

const READS = [
  "JS_REFERENCE_IDENTIFIER",
  "JSX_REFERENCE_IDENTIFIER",
  "JS_IDENTIFIER_ASSIGNMENT",
];

/** Every name a statement reads or assigns, a callback's included. */
const uses = (statement) =>
  new Set(READS.flatMap((kind) => collect(statement, kind).map(txt)));

/** A statement's first line, cut short. */
function head(statement) {
  const line = txt(statement).split("\n")[0] ?? "";
  return line.length > 48 ? `${line.slice(0, 48)}…` : line;
}

export const groupsInOrder = defineRule({
  query: ast("JS_MODULE"),
  run(module) {
    for (const { name, fn } of functions(module)) {
      if (!isComponentName(name) && !isHookName(name)) continue;
      // The run so far: each statement with its group and its names.
      let run = [];
      for (const statement of body(fn).statements ?? []) {
        const at = group(statement);
        if (at === undefined) {
          run = [];
          continue;
        }
        const read = uses(statement);
        // What stands between the last thing it reads and itself.
        const free = run.slice(
          run.findLastIndex((s) => s.names.some((n) => read.has(n))) + 1,
        );
        const above = free.find((s) => s.at > at);
        if (above)
          registerDiagnostic(
            statement,
            "error",
            `${GROUPS[at]} goes above ${GROUPS[above.at].replace(/^A /, "a ")}: move this above \`${head(above.statement)}\`. A component's groups read in order: store subscriptions, other hooks, useState, useReducer, local variables, useCallback, useMemo, useEffect, then the returns.`,
          );
        run.push({ statement, at, names: declares(statement) });
      }
    }
  },
});
