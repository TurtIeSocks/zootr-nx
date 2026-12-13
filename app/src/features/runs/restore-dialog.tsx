import { useEffect, useState } from "react";
import { commands, type RunRow, type SaveSnapshot } from "@/bindings";
import { BasicDialog, CancelFooter } from "@/components/dialogs";
import { RequestError } from "@/components/request-error";
import { Button } from "@/components/ui/button";
import { rereadProgress } from "@/features/runs/progress";
import { clockFor, savedAt, whyText } from "@/features/runs/save-text";
import { call, message } from "@/lib/api";
import { CLOSE_GAME } from "@/lib/config";
import { useRequest } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { toast } from "@/lib/toast";
import { load } from "@/stores/runs";
import { useTargetRunning } from "@/stores/seeds";

/** Props for {@link RestoreDialog}. */
interface RestoreDialogProps {
  row: RunRow;
  open: boolean;
  onClose: () => void;
}

/** A snapshot's line: when, why, play time and checks found. */
function SnapshotLine({ snapshot }: { snapshot: SaveSnapshot }) {
  const facts = [
    whyText(snapshot.why),
    snapshot.played === null ? undefined : clockFor(snapshot.played),
    snapshot.found === null ? undefined : `${snapshot.found} checks`,
  ].filter(Boolean);
  return (
    <span className="flex min-w-0 flex-col">
      <span className="text-ink text-sm tabular-nums">
        {savedAt(snapshot.at)}
      </span>
      <span className="text-ink-muted text-xs">{facts.join(" · ")}</span>
    </span>
  );
}

/** Props for {@link RestoreBody}. */
interface RestoreBodyProps {
  row: RunRow;
  snapshots: SaveSnapshot[] | undefined;
  onClose: () => void;
}

/** The list to pick from, then the ask before the restore. */
function RestoreBody({ row, snapshots, onClose }: RestoreBodyProps) {
  const { busy, run } = useRequest();
  const running = useTargetRunning(row.run.target);
  const [picked, setPicked] = useState<string>();
  const [asking, setAsking] = useState(false);
  const chosen = snapshots?.find((s) => s.name === picked);
  const restore = () =>
    run(async () => {
      if (!chosen) return;
      await call(commands.runRestore(row.run.id, chosen.name));
      await load();
      rereadProgress(row);
      toast.success(`Restored the save from ${savedAt(chosen.at)}`);
      onClose();
    });
  if (asking && chosen) {
    return (
      <>
        <p className="text-[13px] text-ink-muted">
          Restore {row.run.name}'s save from {savedAt(chosen.at)}? Its save as
          it is now is kept as a snapshot first, so this can be undone.
          {running && ` ${CLOSE_GAME}.`}
        </p>
        <RequestError />
        <CancelFooter
          cancel="Cancel"
          start={
            <Button
              variant="ghost"
              className="mr-auto"
              onClick={() => setAsking(false)}
            >
              Back
            </Button>
          }
        >
          <Button
            variant="destructive"
            disabled={busy || running}
            onClick={() => void restore()}
          >
            Restore
          </Button>
        </CancelFooter>
      </>
    );
  }
  return (
    <>
      {snapshots === undefined ? (
        <p className="text-[13px] text-ink-muted">Reading the snapshots…</p>
      ) : snapshots.length === 0 ? (
        <p className="text-[13px] text-ink-muted">
          No snapshots yet. One is taken before every launch, reinstall, seed
          change and restore.
        </p>
      ) : (
        <fieldset
          aria-label="Snapshots"
          className="flex max-h-80 flex-col gap-1 overflow-y-auto"
        >
          {snapshots.map((s) => (
            <label
              key={s.name}
              className="flex cursor-pointer items-center gap-3 rounded-md px-2 py-1.5 hover:bg-surface-sunken has-checked:bg-surface-sunken"
            >
              <input
                type="radio"
                name={`${row.run.id}-snapshot`}
                value={s.name}
                checked={picked === s.name}
                onChange={() => setPicked(s.name)}
              />
              <SnapshotLine snapshot={s} />
            </label>
          ))}
        </fieldset>
      )}
      {running && <p className="text-[13px] text-ink-muted">{CLOSE_GAME}.</p>}
      <CancelFooter>
        <Button
          variant="destructive"
          disabled={!chosen || running}
          onClick={() => setAsking(true)}
        >
          Restore…
        </Button>
      </CancelFooter>
    </>
  );
}

/** Restores a run's save from one of its snapshots, asked twice: the pick,
 * then the restore. Not while its game runs. For the run's menu on its
 * page and on Home. */
export function RestoreDialog({ row, open, onClose }: RestoreDialogProps) {
  const [snapshots, setSnapshots] = useState<SaveSnapshot[]>();
  useEffect(() => {
    if (!open) return;
    setSnapshots(undefined);
    let live = true;
    call(commands.runSnapshots(row.run.id))
      .then((list) => live && setSnapshots(list))
      .catch((e) => {
        if (!live) return;
        setSnapshots([]);
        toast.error(message(e));
      });
    return () => {
      live = false;
    };
  }, [open, row.run.id]);
  return (
    <BasicDialog
      open={open}
      onClose={onClose}
      title="Restore a Save"
      description={`Put back ${row.run.name}'s save as it was`}
    >
      <RequestProvider inline>
        <RestoreBody
          key={String(open)}
          row={row}
          snapshots={snapshots}
          onClose={onClose}
        />
      </RequestProvider>
    </BasicDialog>
  );
}
