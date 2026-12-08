import { useMemo } from "react";
import type { RunRow } from "@/bindings";
import type { DriftView } from "@/components/drift-review";
import { NO_PANES, paneChanges } from "@/lib/drift";
import { settingsChanges } from "@/lib/settings";
import { useConfig } from "@/stores/config";
import { useDraft } from "@/stores/draft";
import { DEFAULTS_FROM } from "@/stores/seeds";

/** What the open run's draft differs from its seed in, or from the defaults
 * while it has none. Worked out where it shows, beside the installed seed's
 * drift the settings pages keep. */
export function useRunDrift(row: RunRow): DriftView {
  const schema = useConfig((s) => s.schema);
  const config = useDraft((s) => s.config);
  const base = row.seed;
  return useMemo(
    () => ({
      changes: settingsChanges(schema, base?.settings ?? {}, config.settings),
      panes: paneChanges(base ?? NO_PANES, config),
      base,
      from: base ? "this seed" : DEFAULTS_FROM,
    }),
    [schema, config, base],
  );
}
