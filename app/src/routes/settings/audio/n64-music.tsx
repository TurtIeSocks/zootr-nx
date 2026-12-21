import { Switch } from "@/components/ui/switch";
import { setN64 } from "@/lib/audio";
import { useRequestState } from "@/lib/request";
import { useScope } from "@/lib/scope";
import { saveDraft, useDraft } from "@/stores/draft";

/** Whether the N64 game's own songs join the pools, rendered with the N64
 * ROM. */
export function N64Music() {
  return (
    <div className="flex flex-wrap items-center gap-3">
      <label htmlFor="n64-music" className="flex min-w-40 flex-1 flex-col">
        <span className="font-medium text-sm">N64 music</span>
        <span className="text-ink-muted text-xs">
          The N64 game's songs join the pools, each in the pool of its role
          there, played with your N64 ROM.
        </span>
      </label>
      <N64Switch />
    </div>
  );
}

/** Turns the N64 music on or off. */
function N64Switch() {
  const on = useDraft((s) => s.config.audio.n64);
  const scope = useScope();
  const save = useRequestState();

  return (
    <Switch
      id="n64-music"
      checked={on ?? false}
      disabled={save.busy}
      onCheckedChange={(c) => save.run(() => saveDraft(setN64(c), scope))}
    />
  );
}
