import { Copy, Network } from "lucide-react";
import { useMemo } from "react";
import { Choice } from "@/features/runs/choice";
import { Hint } from "@/features/runs/hint";
import { RunPick } from "@/features/runs/run-pick";
import { SlotFileField } from "@/features/runs/slot-file-field";
import type { Start, StartKind } from "@/features/runs/start";
import { useDevTools } from "@/stores/config";
import { listed, useRuns } from "@/stores/runs";

/** Props for {@link CopyChoices}. */
interface CopyChoicesProps {
  picked: StartKind;
  value: Start;
  onChange: (patch: Partial<Start>) => void;
}

/** The choices that need a playthrough to compare with: copying one, and
 * an Archipelago slot. Absent until there is one. Subscribes to the
 * playthroughs. */
export function CopyChoices({ picked, value, onChange }: CopyChoicesProps) {
  const rows = useRuns((s) => s.rows);

  const devTools = useDevTools();

  const runs = useMemo(() => listed(rows, devTools), [rows, devTools]);

  if (runs.length === 0) return null;

  return (
    <>
      <Choice
        kind="run"
        picked={picked}
        icon={Copy}
        label="Another playthrough"
        line="Same settings, new seed"
      >
        <RunPick value={value.run} onChange={(run) => onChange({ run })} />
        <Hint />
      </Choice>
      <Choice
        kind="slot"
        picked={picked}
        icon={Network}
        label="Archipelago slot"
        line="Settings come from the file"
      >
        <SlotFileField
          file={value.file}
          onChange={(file) => onChange({ file })}
        />
      </Choice>
    </>
  );
}
