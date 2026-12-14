import { ClipboardPaste, Globe } from "lucide-react";
import { RadioGroup } from "radix-ui";
import { memo } from "react";
import { Choice } from "@/features/runs/choice";
import { CopyChoices } from "@/features/runs/copy-choices";
import { FavoriteChoice } from "@/features/runs/favorite-choice";
import { Hint } from "@/features/runs/hint";
import { SeedEntry } from "@/features/runs/seed-entry";
import { changesFromBase, changeWords } from "@/features/runs/source-counts";
import type { Start, StartKind } from "@/features/runs/start";
import { useConfig } from "@/stores/config";

/** Props for {@link SourcePicker}. */
interface SourcePickerProps {
  value: Start;
  /** Holds still between renders: the picker is memoized on it. */
  onChange: (patch: Partial<Start>) => void;
}

/** "Settings start from": a bordered list of radio rows, the picked one
 * open to hold its picker. It reads the playthroughs to copy from (Archipelago
 * and copying are offered only once there is one) and the favorites itself,
 * and is memoized, so typing elsewhere in the form doesn't draw it. */
export const SourcePicker = memo(function SourcePicker({
  value,
  onChange,
}: SourcePickerProps) {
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
          numberNote="settings from your defaults"
        />
      </Choice>
      <CopyChoices picked={picked} value={value} onChange={onChange} />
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
