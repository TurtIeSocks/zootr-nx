import { useEffect, useState } from "react";
import { commands, type PlandoOptions } from "@/bindings";
import { call, message } from "@/lib/api";
import type { Plando } from "@/lib/plando";
import { useScope } from "@/lib/scope";
import { useConfig } from "@/stores/config";
import { useDraft } from "@/stores/draft";

/** What the draft can pick from with the current settings, kept while a
 * newer read is on its way so the table doesn't blink on each edit. */
export function usePlandoOptions(plando: Plando) {
  const settings = useDraft((s) => s.config.settings);
  const scope = useScope();
  const [game] = useConfig.usePath("config.game");
  const [options, setOptions] = useState<PlandoOptions>();
  const [error, setError] = useState<string>();
  const [loading, setLoading] = useState(true);

  // biome-ignore lint/correctness/useExhaustiveDependencies: reads again whenever the draft, the settings or the dump change
  useEffect(() => {
    let live = true;
    setLoading(true);
    call(commands.plandoOptions(scope))
      .then((o) => {
        if (!live) return;
        setOptions(o);
        setError(undefined);
      })
      .catch((e) => live && setError(message(e)))
      .finally(() => live && setLoading(false));
    return () => {
      live = false;
    };
  }, [plando, settings, game, scope]);

  return { options, error, loading };
}
