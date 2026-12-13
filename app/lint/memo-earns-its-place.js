// A `useMemo` skips its work only on a draw that none of its inputs caused.
// In a component whose every draw is one of the memo's own inputs changing
// (it takes nothing, holds no state, and the memo depends on all it
// subscribes to), the memo never skips: it's the derive plus a compare.
// A hook is left alone: it draws with whoever calls it, and the caller's
// state, props and other subscriptions can't be seen from inside it.
import { ast, defineRule, registerDiagnostic } from "@biomejs/runtime/plugin";
import {
  args,
  functions,
  hookCalls,
  hooksOf,
  isComponentName,
  PASS,
  params,
  selectsStore,
} from "./lib/ast.js";

/** React hooks that never draw the component. */
const QUIET = new Set([
  "useEffect",
  "useId",
  "useImperativeHandle",
  "useInsertionEffect",
  "useLayoutEffect",
  "useRef",
]);

export const memoEarnsItsPlace = defineRule({
  query: ast("JS_MODULE"),
  run(module) {
    for (const f of functions(module)) {
      // A hook's draws are its caller's, which this can't see.
      if (!isComponentName(f.name)) continue;
      // Props: its parent's draws are its own.
      if (params(f.fn).length > 0) continue;
      const calls = hookCalls(f.fn);
      // State, context or a custom hook can draw it too.
      const drawn = (h) =>
        !PASS.has(h.last) && !QUIET.has(h.last) && !selectsStore(h);
      if (calls.some(drawn)) continue;
      const { subs, madeFrom } = hooksOf(f.fn);
      if (subs.length === 0) continue;
      for (const memo of calls.filter((h) => h.last === "useMemo")) {
        const deps = args(memo.call)[1];
        if (!deps) continue;
        const from = madeFrom(deps);
        if (!subs.every((sub) => from.has(sub))) continue;
        registerDiagnostic(
          memo.call,
          "error",
          `Every draw of ${f.name} is a change to one of this memo's inputs, so it never skips its work. Compute the value in the body. If something compares its identity (a memo child, an effect's deps), keep it under a biome-ignore that says what.`,
        );
      }
    }
  },
});
