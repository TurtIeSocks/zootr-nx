import { use } from "react";
import type { Overlay } from "@/bindings";
import { useRequest } from "@/lib/request";
import { useScope } from "@/lib/scope";
import { ShownContext } from "@/routes/settings/shown-context";
import { saveDraft } from "@/stores/draft";

/** Saves `overlays` as the scope's mods, showing them meanwhile. Read
 * inside the load order's request. */
export function useChangeMods() {
  const { run } = useRequest();
  const scope = useScope();
  const { setShown } = use(ShownContext);

  return (overlays: Overlay[]) => {
    setShown(overlays);
    return run(() => saveDraft({ overlays }, scope)).finally(() =>
      setShown(null),
    );
  };
}
