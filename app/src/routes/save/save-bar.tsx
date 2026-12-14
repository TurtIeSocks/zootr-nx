import { TriangleAlert } from "lucide-react";
import { useEffect, useState } from "react";
import { commands, type SaveEdit } from "@/bindings";
import { Callout } from "@/components/callout";
import { linkClass } from "@/components/styles";
import { UnsavedBar } from "@/components/unsaved-bar";
import { call } from "@/lib/api";
import { CLOSE_GAME } from "@/lib/config";
import { count } from "@/lib/format";
import { useRequest } from "@/lib/request";
import { discard, usePendingCount } from "@/lib/save/tabs";
import { useRoute } from "@/stores/route";
import { useSeeds } from "@/stores/seeds";
import { useUi } from "@/stores/ui";

/** Props for {@link SaveBar}. */
interface SaveBarProps {
  onSaved: (edit: SaveEdit) => void;
  /** Reads the slot again. */
  onReload: () => void;
}

/** What's pending, Discard and Save. Saving over a file the game wrote
 * since it was read asks to reload first. Takes its request from the
 * provider around it. */
export function SaveBar({ onSaved, onReload }: SaveBarProps) {
  const slot = useUi((s) => s.save.slot);

  const n = usePendingCount();

  // biome-ignore lint/plugin: the write bar sets it when the game wrote the file, and the callout above it reads it, siblings that meet here
  const [stale, setStale] = useState<number>();

  // Nothing pending (a save, Discard, a slot switch) ends what it warned of.
  useEffect(() => {
    if (n === 0) setStale(undefined);
  }, [n]);

  if (n === 0 || slot === null) return null;

  return (
    <>
      {stale !== undefined && (
        <Callout
          tone="gold"
          icon={TriangleAlert}
          action={
            <button
              type="button"
              className={linkClass}
              onClick={() => {
                useUi.setPath("save.stamp", stale);
                setStale(undefined);
                onReload();
              }}
            >
              Reload
            </button>
          }
        >
          The game wrote slot {slot} since it was read. Reload to put your
          changes on the new file.
        </Callout>
      )}
      <WriteBar onSaved={onSaved} onStale={setStale} />
    </>
  );
}

/** Props for {@link WriteBar}. */
interface WriteBarProps {
  onSaved: (edit: SaveEdit) => void;
  /** The game wrote the file since it was read, at this stamp. */
  onStale: (stamp: number) => void;
}

/** The unsaved bar: the count, or why saving failed, Discard and Save.
 * Subscribes to the slot, the count, whether the game runs and the
 * request. */
function WriteBar({ onSaved, onStale }: WriteBarProps) {
  const slot = useUi((s) => s.save.slot);
  const running = useSeeds((s) => s.running);

  const n = usePendingCount();

  const save = useRequest();

  const write = () =>
    save.run(async () => {
      if (slot === null) return;
      const run = useRoute.getState().run;
      const { stamp, presets, edits } = useUi.getState().save;
      const rows = await call(commands.saveSlots(run));
      const now = rows.find((r) => r.slot === slot)?.stamp;
      if (now !== undefined && now !== stamp) return onStale(now);
      const edit = await call(
        commands.saveWrite(slot, { presets, edits }, stamp ?? 0, run),
      );
      // The write moved the file's stamp: take it, so the next save here
      // doesn't read as the game's. The file is written either way, so a
      // failed read leaves the stamp for the reload to take.
      const after = await call(commands.saveSlots(run)).catch(() => undefined);
      // Another run opened meanwhile: the work showing is its own.
      if (useUi.getState().save.run !== run) return onSaved(edit);
      discard();
      useUi.setPath(
        "save.stamp",
        after?.find((r) => r.slot === slot)?.stamp ?? null,
      );
      onSaved(edit);
    });

  return (
    <UnsavedBar
      message={`${count(n, "change")} to slot ${slot}`}
      error={save.error}
      busy={save.busy}
      saveLabel="Save"
      why={running ? `${CLOSE_GAME}: it writes over its saves` : undefined}
      onDiscard={discard}
      onSave={write}
    />
  );
}
