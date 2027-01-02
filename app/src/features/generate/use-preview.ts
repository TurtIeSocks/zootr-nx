import { useEffect, useState } from "react";
import { commands, type Preview } from "@/bindings";
import { call } from "@/lib/api";
import { useScope } from "@/lib/scope";
import { useConfig } from "@/stores/config";
import { useDraft } from "@/stores/draft";

/** What the draft's settings would deal, kept while a newer read is on its
 * way so the line over the settings doesn't blink on each edit. */
export function usePreview(): Preview | undefined {
  const game = useConfig((s) => s.config.game);

  const settings = useDraft((s) => s.config.settings);
  const place = useDraft((s) => s.config.place);

  const scope = useScope();

  const [preview, setPreview] = useState<Preview>();

  // biome-ignore lint/correctness/useExhaustiveDependencies: reads again whenever the draft, its settings or the dump change
  useEffect(() => {
    let live = true;
    call(commands.seedPreview(scope))
      .then((p) => live && setPreview(p))
      .catch(() => live && setPreview(undefined));
    return () => {
      live = false;
    };
  }, [settings, place, game, scope]);

  return preview;
}
