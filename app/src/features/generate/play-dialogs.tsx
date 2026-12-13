import { useEffect } from "react";
import type { RunRow } from "@/bindings";
import { PendingDialog } from "@/features/generate/pending-dialog";
import { RebuildDialog } from "@/features/generate/rebuild-dialog";
import {
  askKey,
  launchOrAsk,
  type PlayOwner,
  startLaunch,
} from "@/features/generate/use-play";
import { useRequest } from "@/lib/request";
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
  useEffect(
    () => () => {
      useSeeds.setPath("asks", ({ [at]: _, ...rest }) => rest);
    },
    [at],
  );
  return (
    <>
      <PendingAsk row={row} owner={owner} />
      <RebuildAsk row={row} owner={owner} />
    </>
  );
}

/** The question of settings changed since the seed. Subscribes to how many
 * its button or menu asked about. */
function PendingAsk({ row, owner }: PlayDialogsProps) {
  const at = askKey(row, owner);
  const changes = useSeeds((s) => s.asks[at]?.changes);
  const { run } = useRequest();
  return (
    <PendingDialog
      changes={changes}
      onClose={() => useSeeds.setPath(`asks.${at}`, {})}
      onPlay={() => launchOrAsk(row, run, at)}
      onGenerate={() => void generateRun(row.run.id, null)}
    />
  );
}

/** The question of a game build without the installed hook patch. Subscribes
 * to the target its button or menu asked about and the target's build. */
function RebuildAsk({ row, owner }: PlayDialogsProps) {
  const at = askKey(row, owner);
  const name = useSeeds((s) => s.asks[at]?.target);
  const build = useBuild(row.run.target);
  const { run } = useRequest();
  return (
    <RebuildDialog
      name={name}
      build={build}
      onClose={() => useSeeds.setPath(`asks.${at}`, {})}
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
