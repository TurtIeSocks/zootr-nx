import { useEffect } from "react";
import type { RunRow } from "@/bindings";
import { PendingDialog } from "@/features/generate/pending-dialog";
import { RebuildDialog } from "@/features/generate/rebuild-dialog";
import { useKept } from "@/features/generate/use-kept";
import {
  askKey,
  closeAsks,
  launchOrAsk,
  openAsks,
  type PlayOwner,
  setAsk,
  startLaunch,
} from "@/features/generate/use-play";
import { useRun } from "@/lib/request";
import { generateRun, launchRun } from "@/stores/run-play";
import { rebuild, useBuild, useSeeds } from "@/stores/seeds";

/** Props for {@link PlayDialogs}. */
interface PlayDialogsProps {
  row: RunRow;
  /** The Play they answer for: its button or its menu item. */
  owner: PlayOwner;
}

/** The questions a Play owes before it launches, open while its button or
 * menu item has asked them: render them beside it. Its asks go with it when
 * it unmounts. */
export function PlayDialogs({ row, owner }: PlayDialogsProps) {
  const at = askKey(row, owner);

  useEffect(() => {
    openAsks(at);
    return () => closeAsks(at);
  }, [at]);

  return (
    <>
      <PendingAsk row={row} owner={owner} />
      <RebuildAsk row={row} owner={owner} />
    </>
  );
}

/** The question of settings changed since the seed. Subscribes to how many
 * its button or menu asked about, and draws its dialog from the first ask on:
 * a Play never asked has none mounted. */
function PendingAsk({ row, owner }: PlayDialogsProps) {
  const at = askKey(row, owner);

  const changes = useSeeds((s) => s.asks[at]?.changes);

  const kept = useKept(changes);

  if (kept === undefined) return null;

  return <PendingAnswer row={row} at={at} changes={changes} />;
}

/** Props for {@link PendingAnswer}. */
interface PendingAnswerProps {
  row: RunRow;
  at: string;
  changes: number | undefined;
}

/** The dialog of {@link PendingAsk}, with its answers. */
function PendingAnswer({ row, at, changes }: PendingAnswerProps) {
  const run = useRun();

  return (
    <PendingDialog
      changes={changes}
      onClose={() => setAsk(at, {})}
      onPlay={() => launchOrAsk(row, run, at)}
      onGenerate={() => void generateRun(row.run.id, null)}
    />
  );
}

/** The question of a game build without the installed hook patch. Subscribes
 * to the target its button or menu asked about, and draws its dialog from the
 * first ask on. */
function RebuildAsk({ row, owner }: PlayDialogsProps) {
  const at = askKey(row, owner);

  const name = useSeeds((s) => s.asks[at]?.target);

  const kept = useKept(name);

  if (kept === undefined) return null;

  return <RebuildAnswer row={row} at={at} name={name} />;
}

/** Props for {@link RebuildAnswer}. */
interface RebuildAnswerProps {
  row: RunRow;
  at: string;
  name: string | undefined;
}

/** The dialog of {@link RebuildAsk}, with its answers. Subscribes to the
 * target's build. */
function RebuildAnswer({ row, at, name }: RebuildAnswerProps) {
  const build = useBuild(row.run.target);
  const run = useRun();

  return (
    <RebuildDialog
      name={name}
      build={build}
      onClose={() => setAsk(at, {})}
      onPlay={() => void startLaunch(row.run.id, run)}
      onRebuild={() =>
        run(async () => {
          // A rebuild that ends without the build current throws.
          if (name && (await rebuild(name))) await launchRun(row.run.id);
        })
      }
    />
  );
}
