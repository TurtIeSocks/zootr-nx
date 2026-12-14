import { Check } from "lucide-react";
import { InlineError } from "@/components/callout";
import { SavedPath } from "@/features/targets/saved-path";
import { APP_FIELDS } from "@/lib/app-fields";
import { saveConfig, useConfig } from "@/stores/config";
import { useNoDump } from "@/stores/seeds";

/** The game dump's path, with Save, which extracts it. Under it, whether
 * the saved dump is ready, gone, or why the last Save failed. Keyed by the
 * saved path, it starts again on each save. */
export function GameDump() {
  const saved = useConfig((s) => s.config.game);

  return (
    <SavedPath
      field={APP_FIELDS.game}
      pick="file"
      extensions={["nup"]}
      placeholder="/path/to/oot.nup"
      saved={saved}
      save={(game) => saveConfig({ game })}
      saving="Extracting"
      status={<Ready />}
    />
  );
}

/** Whether the saved dump is there to read: a tick once it is, or why
 * it isn't once one was saved. */
function Ready() {
  const saved = useConfig((s) => s.config.game !== null);

  const why = useNoDump();

  if (!saved) return null;

  if (why) return <InlineError error={why} />;

  return (
    <p className="flex items-center gap-1 text-primary-ink text-xs">
      <Check className="size-3.5" /> Ready, with the 1.1.1 update
    </p>
  );
}
