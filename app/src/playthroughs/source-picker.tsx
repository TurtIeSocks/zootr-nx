import {
  ClipboardPaste,
  Copy,
  Globe,
  Heart,
  type LucideIcon,
  Network,
} from "lucide-react";
import { RadioGroup } from "radix-ui";
import { memo, type ReactNode, useId, useMemo } from "react";
import { Field } from "@/components/field";
import { NativeSelect } from "@/components/native-select";
import { cn } from "@/lib/utils";
import { SeedEntry } from "@/playthroughs/seed-entry";
import type { SeedRead } from "@/playthroughs/seed-read";
import { SlotFileField } from "@/playthroughs/slot-file-field";
import {
  changesFromBase,
  changeWords,
  runSource,
} from "@/playthroughs/source-counts";
import { useConfig, useDevTools } from "@/stores/config";
import { useRunDrafts } from "@/stores/draft";
import { listed, useRuns } from "@/stores/runs";

/** What a new playthrough's settings start from. */
export type StartKind = "defaults" | "favorite" | "run" | "share" | "slot";

/** The choice and what each row's picker holds. */
export interface Start {
  kind: StartKind;
  /** The favorite's name. */
  favorite: string;
  /** The playthrough's id. */
  run: string;
  /** The share string or seed number typed in, or "". */
  share: string;
  /** The slot's `.apznx`, or "". */
  file: string;
}

/** Props for {@link SourcePicker}. */
interface SourcePickerProps {
  value: Start;
  /** Holds still between renders: the picker is memoized on it. */
  onChange: (patch: Partial<Start>) => void;
  /** What the share string or seed typed in is. */
  seed: SeedRead;
}

/** Props for {@link Choice}. */
interface ChoiceProps {
  kind: StartKind;
  picked: StartKind;
  icon: LucideIcon;
  label: string;
  line: string;
  disabled?: boolean;
  /** The picker, shown while the row is picked. */
  children?: ReactNode;
}

/** One radio row, opening to its picker while it is the one picked. */
function Choice({
  kind,
  picked,
  icon: Icon,
  label,
  line,
  disabled,
  children,
}: ChoiceProps) {
  const id = useId();
  const open = kind === picked;
  return (
    <div
      data-open={open}
      className={cn(
        "transition-colors duration-(--duration-fast)",
        open && "bg-primary-soft",
      )}
    >
      <label
        htmlFor={id}
        className={cn(
          "flex cursor-pointer items-center gap-3 px-3 py-2.5",
          disabled && "cursor-not-allowed opacity-60",
        )}
      >
        <RadioGroup.Item
          id={id}
          value={kind}
          disabled={disabled}
          className="grid size-4.5 shrink-0 place-items-center rounded-full border-[1.5px] border-control-border bg-surface outline-none focus-visible:shadow-[0_0_0_1px_var(--focus)] data-[state=checked]:border-primary data-[state=checked]:bg-primary"
        >
          <RadioGroup.Indicator className="size-1.5 rounded-full bg-on-primary" />
        </RadioGroup.Item>
        <Icon
          aria-hidden
          className={cn(
            "size-4 shrink-0 text-ink-muted",
            open && (kind === "slot" ? "text-ap-ink" : "text-primary-ink"),
          )}
        />
        <span className="min-w-0 text-[13px]">
          <span className="font-semibold text-sm">{label}</span>{" "}
          <span className="text-ink-muted">{line}</span>
        </span>
      </label>
      {open && children && (
        <div className="flex flex-col gap-2 pr-3 pb-3 pl-[46px]">
          {children}
        </div>
      )}
    </div>
  );
}

/** What each of `names` offers, with its count of changes. */
function Pick({
  label,
  value,
  onChange,
  options,
}: {
  label: string;
  value: string;
  onChange: (v: string) => void;
  options: { value: string; text: string }[];
}) {
  const id = useId();
  return (
    <Field id={id} label={label}>
      <NativeSelect
        id={id}
        value={value}
        onChange={(e) => onChange(e.target.value)}
      >
        {options.map((o) => (
          <option key={o.value} value={o.value}>
            {o.text}
          </option>
        ))}
      </NativeSelect>
    </Field>
  );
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
  const [rows] = useRuns.usePath("rows");
  const [favorites] = useConfig.usePath("config.favorites");
  const devTools = useDevTools();
  const runs = useMemo(() => listed(rows, devTools), [rows, devTools]);
  const [schema] = useConfig.usePath("schema");
  const [config] = useConfig.usePath("config");
  const drafts = useRunDrafts((s) => s.drafts);
  const base = useMemo(() => changesFromBase(schema, config), [schema, config]);
  const favoriteOptions = useMemo(
    () =>
      favorites.map((f) => ({
        value: f.name,
        text: `${f.name} · ${changeWords(changesFromBase(schema, f))}`,
      })),
    [schema, favorites],
  );
  const runOptions = useMemo(
    () =>
      runs.map((r) => ({
        value: r.run.id,
        text: `${r.run.name} · ${changeWords(changesFromBase(schema, runSource(r, drafts)))}`,
      })),
    [schema, runs, drafts],
  );
  const picked = value.kind;
  const hint = (
    <p className="text-ink-muted text-xs">
      You can still change any setting until you first play
    </p>
  );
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
        line={`${changeWords(base)} from the base game`}
      >
        {hint}
      </Choice>
      <Choice
        kind="favorite"
        picked={picked}
        icon={Heart}
        label="A favorite"
        line={favorites.length ? "Saved settings you reuse" : "None saved yet"}
        disabled={favorites.length === 0}
      >
        <Pick
          label="Favorite"
          value={value.favorite}
          onChange={(favorite) => onChange({ favorite })}
          options={favoriteOptions}
        />
        {hint}
      </Choice>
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
            <Pick
              label="Playthrough"
              value={value.run}
              onChange={(run) => onChange({ run })}
              options={runOptions}
            />
            {hint}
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
