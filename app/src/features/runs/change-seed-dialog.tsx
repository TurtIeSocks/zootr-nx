import { TriangleAlert } from "lucide-react";
import { RadioGroup } from "radix-ui";
import { useId, useState } from "react";
import type { RunRow } from "@/bindings";
import { Callout } from "@/components/callout";
import { BasicDialog, CancelFooter } from "@/components/dialogs";
import { Button } from "@/components/ui/button";
import { CloseGameNote } from "@/features/runs/close-game-note";
import { useRunPlayed } from "@/features/runs/progress";
import { playedFor } from "@/features/runs/row-text";
import { SeedEntry } from "@/features/runs/seed-entry";
import { useSeedReady } from "@/features/runs/seed-read";
import { rerollRun } from "@/stores/run-play";
import { useSeeds, useTargetRunning } from "@/stores/seeds";

/** Props for {@link ChangeSeedDialog}. */
interface ChangeSeedDialogProps {
  row: RunRow;
  open: boolean;
  onClose: () => void;
}

/** Changes a run's seed, started or not: a new random one, or a share
 * string or seed number. The seed is built first and the save is wiped
 * only once it is, so a failed build leaves the run as it was. A started
 * run is warned first. Not while its game runs. */
export function ChangeSeedDialog({
  row,
  open,
  onClose,
}: ChangeSeedDialogProps) {
  // biome-ignore lint/plugin: the radio group and the seed entry write the choice, and the seed entry and the button read it.
  const [pick, setPick] = useState<"random" | "given">("random");
  // biome-ignore lint/plugin: the seed entry writes the text, and the button and the change handler read it.
  const [text, setText] = useState("");

  const started = row.state === "started";

  return (
    <BasicDialog
      open={open}
      onClose={onClose}
      title="Change seed"
      description={`A different seed for ${row.run.name}`}
    >
      {started && <WipeWarning row={row} />}
      <RadioGroup.Root
        aria-label="New seed"
        value={pick}
        onValueChange={(v) => setPick(v as "random" | "given")}
        className="flex flex-col gap-3"
      >
        <Pick value="random">A new random seed</Pick>
        <Pick value="given">A share string or seed</Pick>
      </RadioGroup.Root>
      {pick === "given" && (
        <SeedEntry
          value={text}
          onChange={setText}
          numberNote="settings stay as they are"
        />
      )}
      <CloseGameNote target={row.run.target} />
      <CancelFooter>
        <ChangeButton
          row={row}
          text={pick === "random" ? null : text}
          onChange={() => {
            onClose();
            void rerollRun(row.run.id, pick === "random" ? null : text.trim());
          }}
        />
      </CancelFooter>
    </BasicDialog>
  );
}

/** One radio row of the dialog's choice. */
function Pick({
  value,
  children,
}: {
  value: "random" | "given";
  children: string;
}) {
  const id = useId();

  return (
    <label htmlFor={id} className="flex cursor-pointer items-center gap-2.5">
      <RadioGroup.Item
        id={id}
        value={value}
        className="grid size-4.5 shrink-0 place-items-center rounded-full border-[1.5px] border-control-border bg-surface outline-none focus-visible:shadow-[0_0_0_1px_var(--focus)] data-[state=checked]:border-primary data-[state=checked]:bg-primary"
      >
        <RadioGroup.Indicator className="size-1.5 rounded-full bg-on-primary" />
      </RadioGroup.Item>
      <span className="font-medium text-sm">{children}</span>
    </label>
  );
}

/** What a started run is told before its save goes: it's wiped, a
 * snapshot is kept, and how long it has been played. */
function WipeWarning({ row }: { row: RunRow }) {
  const played = useRunPlayed(row);

  return (
    <Callout tone="gold" icon={TriangleAlert}>
      <b className="font-semibold">
        This wipes the save. A snapshot is kept and you can restore it.
      </b>
      {played !== undefined &&
        ` ${row.run.name} has ${playedFor(played)} played.`}
    </Callout>
  );
}

/** Props for {@link ChangeButton}. */
interface ChangeButtonProps {
  row: RunRow;
  /** The share string or seed asked for, or null for a random one. */
  text: string | null;
  onChange: () => void;
}

/** The button that changes the seed, off while a seed is being made, the
 * game runs or the seed asked for can't be built. Subscribes to those. */
function ChangeButton({ row, text, onChange }: ChangeButtonProps) {
  const busy = useSeeds((s) => s.busy);

  const ready = useSeedReady(text ?? "");

  const running = useTargetRunning(row.run.target);

  return (
    <Button
      variant={row.state === "started" ? "destructive" : "default"}
      disabled={busy || running || !(text === null || ready)}
      onClick={onChange}
    >
      Change seed
    </Button>
  );
}
