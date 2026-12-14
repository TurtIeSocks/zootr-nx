import { type ReactNode, use, useMemo } from "react";
import { filtered } from "@/lib/exclude";
import {
  LocationsContext,
  ShownContext,
} from "@/routes/settings/locations-context";
import { useShell } from "@/stores/shell";

/** Gives what it holds the checks the filter shows. Subscribes to the
 * filter, so typing redraws what reads the checks, not the pane. */
export function ShownChecks({ children }: { children: ReactNode }) {
  const query = useShell((s) => s.settings?.locations?.query ?? "");

  const { checks } = use(LocationsContext);

  const shown = useMemo(() => filtered(checks, query), [checks, query]);

  return <ShownContext value={shown}>{children}</ShownContext>;
}
