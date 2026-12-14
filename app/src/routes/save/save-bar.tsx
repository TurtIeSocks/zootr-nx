import { TriangleAlert } from "lucide-react";
import { useEffect } from "react";
import { commands, type SaveEdit } from "@/bindings";
import { Callout } from "@/components/callout";
import { linkClass } from "@/components/styles";
import { UnsavedBar } from "@/components/unsaved-bar";
import { call } from "@/lib/api";
import { CLOSE_GAME } from "@/lib/config";
import { count } from "@/lib/format";
import { useBusy, useRequestError, useRun } from "@/lib/request";
import { discard, usePendingCount } from "@/lib/save/tabs";
import { useRoute } from "@/stores/route";
import { useSeeds } from "@/stores/seeds";
import { useShell } from "@/stores/shell";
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

  // Nothing pending (a save, Discard, a slot switch) ends what it warned of.
  useEffect(() => {
    if (n === 0) useShell.setPath("pages.save.stale", undefined);
  }, [n]);

  // And so does the bar going.
  useEffect(() => () => useShell.setPath("pages.save.stale", undefined), []);

  if (n === 0 || slot === null) return null;

  return (
    <>
      <StaleNote onReload={onReload} />
      <WriteBar onSaved={onSaved} />
    </>
  );
}

/** Says the game wrote the slot since it was read, with Reload. Subscribes
 * to the stamp and the slot. */
function StaleNote({ onReload }: Pick<SaveBarProps, "onReload">) {
  const slot = useUi((s) => s.save.slot);
  const stale = useShell((s) => s.pages?.save?.stale);

  if (stale === undefined) return null;

  return (
    <Callout
      tone="gold"
      icon={TriangleAlert}
      action={
        <button
          type="button"
          className={linkClass}
          onClick={() => {
            useUi.setPath("save.stamp", stale);
            useShell.setPath("pages.save.stale", undefined);
            onReload();
          }}
        >
          Reload
        </button>
      }
    >
      The game wrote slot {slot} since it was read. Reload to put your changes
      on the new file.
    </Callout>
  );
}

/** Props for {@link WriteBar}. */
interface WriteBarProps {
  onSaved: (edit: SaveEdit) => void;
}

/** The unsaved bar: the count, or why saving failed, Discard and Save.
 * Subscribes to the slot, the count, whether the game runs and the
 * request. */
function WriteBar({ onSaved }: WriteBarProps) {
  const slot = useUi((s) => s.save.slot);
  const running = useSeeds((s) => s.running);

  const n = usePendingCount();

  const busy = useBusy();
  const error = useRequestError();
  const run = useRun();

  const write = () =>
    run(async () => {
      if (slot === null) return;
      const run = useRoute.getState().run;
      const { stamp, presets, edits } = useUi.getState().save;
      const rows = await call(commands.saveSlots(run));
      const now = rows.find((r) => r.slot === slot)?.stamp;
      if (now !== undefined && now !== stamp)
        return useShell.setPath("pages.save.stale", now);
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
      error={error}
      busy={busy}
      saveLabel="Save"
      why={running ? `${CLOSE_GAME}: it writes over its saves` : undefined}
      onDiscard={discard}
      onSave={write}
    />
  );
}
