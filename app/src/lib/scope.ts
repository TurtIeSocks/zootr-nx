import { createContext, useContext } from "react";
import type { Scope } from "@/bindings";
import { useRoute } from "@/stores/route";

/** The draft a pane reads and writes: the defaults for new runs, or one
 * run's. The shell provides it from the route. */
export const ScopeContext = createContext<Scope>("Global");

/** The scope of the pane around the caller. */
export const useScope = () => useContext(ScopeContext);

/** The scope of the run open, or Global outside one. */
export const scopeOf = (run: string | null): Scope =>
  run === null ? "Global" : { Run: run };

/** The run `scope` is, or null for Global. */
export const runOf = (scope: Scope): string | null =>
  scope === "Global" ? null : scope.Run;

/** The scope the route is in now, for code outside a component. */
export const currentScope = (): Scope => scopeOf(useRoute.getState().run);
