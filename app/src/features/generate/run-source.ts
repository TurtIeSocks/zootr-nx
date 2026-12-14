import { useMemo } from "react";
import { markedChips, settingsChanges } from "@/lib/settings";
import { useConfig, useDevTools } from "@/stores/config";
import { useDraft } from "@/stores/draft";

/** Where a run's settings stand: what they came from, in words, and how
 * many are on. */
export interface RunSource {
  /** "your defaults", or "the favorite Kakariko rush". */
  from: string;
  on: number;
}

/** The open run's source. A run keeps no record of where its settings came
 * from, so a favorite whose settings it matches names it; anything else
 * reads as the defaults it started from. */
export function useRunSource(): RunSource {
  const schema = useConfig((s) => s.schema);
  const favorites = useConfig((s) => s.config.favorites);

  const devTools = useDevTools();
  const settings = useDraft((s) => s.config.settings);

  return useMemo(() => {
    const defs = schema.filter((d) => devTools || !d.experimental);
    const on = markedChips(defs, schema, settings, null).length;
    const favorite = favorites.find(
      (f) => settingsChanges(schema, f.settings, settings).length === 0,
    );
    return {
      from: favorite ? `the favorite ${favorite.name}` : "your defaults",
      on,
    };
  }, [schema, favorites, devTools, settings]);
}
