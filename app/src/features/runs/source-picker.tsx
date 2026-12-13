import { ClipboardPaste, Copy, Globe, Network } from "lucide-react";
import { RadioGroup } from "radix-ui";
import { memo, useMemo } from "react";
import { Choice } from "@/features/runs/choice";
import { FavoriteChoice } from "@/features/runs/favorite-choice";
import { Hint } from "@/features/runs/hint";
import { RunPick } from "@/features/runs/run-pick";
import { SeedEntry } from "@/features/runs/seed-entry";
import type { SeedRead } from "@/features/runs/seed-read";
import { SlotFileField } from "@/features/runs/slot-file-field";
import { changesFromBase, changeWords } from "@/features/runs/source-counts";
import type { Start, StartKind } from "@/features/runs/start";
import { useConfig, useDevTools } from "@/stores/config";
import { listed, useRuns } from "@/stores/runs";

/** Props for {@link SourcePicker}. */
interface SourcePickerProps {
  value: Start;
  /** Holds still between renders: the picker is memoized on it. */
  onChange: (patch: Partial<Start>) => void;
  /** What the share string or seed typed in is. */
  seed: SeedRead;
}

/** "Settings start from": a bordered list of radio rows, the picked one
 * open to hold its picker. It reads the playthroughs to copy from (Archipelago
 * and copying are offered only once there is one) and the favorites itself,
 * and is memoized, so typing elsewhere in the form doesn't draw it. */
export const SourcePicker = memo(function SourcePicker({
  value,
  onChange,
  seed,
}: SourcePickerProps) {
  const rows = useRuns((s) => s.rows);
  const devTools = useDevTools();
  const runs = useMemo(() => listed(rows, devTools), [rows, devTools]);
  const picked = value.kind;
  return (
    <RadioGroup.Root
      aria-label="Settings start from"
      value={picked}
      onValueChange={(kind) => onChange({ kind: kind as StartKind })}
      className="divide-y divide-line overflow-hidden rounded-lg border border-line-strong"
    >
      <Choice
        kind="defaults"
        picked={picked}
        icon={Globe}
        label="Your defaults"
        line={<BaseLine />}
      >
        <Hint />
      </Choice>
      <FavoriteChoice
        picked={picked}
        favorite={value.favorite}
        onChange={onChange}
      />
      <Choice
        kind="share"
        picked={picked}
        icon={ClipboardPaste}
        label="From a share string or seed"
        line="Someone's settings and seed"
      >
        <SeedEntry
          value={value.share}
          onChange={(share) => onChange({ share })}
          read={seed}
          numberNote="settings from your defaults"
        />
      </Choice>
      {runs.length > 0 && (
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
      )}
    </RadioGroup.Root>
  );
});

/** What the user's defaults change, said as the first row's line. Subscribes
 * to the schema and the config, and has no props, so only they draw it. */
const BaseLine = memo(function BaseLine() {
  const schema = useConfig((s) => s.schema);
  const config = useConfig((s) => s.config);
  return `${changeWords(changesFromBase(schema, config))} from the base game`;
});
