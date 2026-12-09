import { Link2, Lock, type LucideIcon, RotateCcw } from "lucide-react";
import {
  Fragment,
  memo,
  type ReactNode,
  useEffect,
  useMemo,
  useState,
} from "react";
import type { Requires, SettingDef } from "@/bindings";
import { TipButton } from "@/components/tip-button";
import { Input } from "@/components/ui/input";
import { Segmented } from "@/components/ui/segmented";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { useRequest } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import {
  affects,
  chosen,
  controlFor,
  forcedPick,
  isOn,
  isSwitch,
  numberOf,
  type Patch,
  pickWord,
  switchedOn,
} from "@/lib/settings";
import { cn } from "@/lib/utils";
import { ApBadge, Row } from "@/settings/row";
import {
  controlId,
  heldPicks,
  labelId,
  useLockedBy,
  useTucked,
  useUnmet,
} from "@/settings/setting";
import { revealSetting } from "@/shell/find/reveal";
import { useConfig } from "@/stores/config";
import { changeDraft, useDraft } from "@/stores/draft";
import {
  DEFAULTS_FROM,
  useDrifted,
  useDriftFrom,
  useDriftSettings,
} from "@/stores/scope-drift";

/** Props for {@link SettingRow}. */
export interface SettingRowProps {
  def: SettingDef;
}

/** One schema entry and its control, with a reset while it's changed and
 * the reason while a parent locks it. Its changes save one at a time, and
 * one that fails says why under it. */
export const SettingRow = memo(function SettingRow({ def }: SettingRowProps) {
  const hidden = useTucked(def);
  // Folds away rather than vanishing, and stays mounted so its value and
  // any pending request survive. Its rule goes with it.
  return (
    <div
      inert={hidden}
      aria-hidden={hidden}
      className={cn(
        "relative grid transition-[grid-template-rows,opacity] duration-(--duration-slow) ease-out",
        hidden ? "grid-rows-[0fr] opacity-0 before:hidden" : "grid-rows-[1fr]",
      )}
    >
      <div className="min-h-0 overflow-hidden">
        <RequestProvider>
          <SettingRowFrame def={def} />
        </RequestProvider>
      </div>
    </div>
  );
});

/** Props for {@link LockedBy}. */
export interface LockedByProps {
  /** The setting that forces this one on. */
  parent: SettingDef;
  /** The option it forces, for a choice. */
  pick?: string;
}

/** Props for {@link SettingLink}. */
interface SettingLinkProps {
  def: SettingDef;
}

/** A setting's name in a caption, which jumps to its row. */
function SettingLink({ def }: SettingLinkProps) {
  return (
    <button
      type="button"
      onClick={() => revealSetting(def)}
      className="cursor-pointer font-medium text-ink-muted underline-offset-2 hover:text-ink hover:underline focus-visible:underline focus-visible:outline-none"
    >
      {def.label}
    </button>
  );
}

/** A faint line under a setting, after its icon, saying how another
 * setting holds it. */
function Hint({
  icon: Icon,
  children,
}: {
  icon: LucideIcon;
  children: ReactNode;
}) {
  return (
    <p className="mt-1.5 flex items-center gap-1 text-ink-faint text-xs">
      <Icon className="size-3" />
      {children}
    </p>
  );
}

/** "On because of Parent", or "Pick because of Parent" for a choice, under
 * a locked setting. */
export function LockedBy({ parent, pick }: LockedByProps) {
  return (
    <Hint icon={Link2}>
      {pick ?? "On"} because of <SettingLink def={parent} />
    </Hint>
  );
}

/** Props for {@link Affects}. */
interface AffectsProps {
  /** The settings its picks can force. */
  forced: SettingDef[];
}

/** "Affects Other, Another", under a choice whose picks force others,
 * whatever it's picked now. */
function Affects({ forced }: AffectsProps) {
  return (
    <Hint icon={Link2}>
      Affects
      <span>
        {forced.map((d, i) => (
          <Fragment key={d.id}>
            {i > 0 && ", "}
            <SettingLink def={d} />
          </Fragment>
        ))}
      </span>
    </Hint>
  );
}

/** Props for {@link Needs}. */
interface NeedsProps {
  /** What the greyed-out setting waits on, any one of it. */
  needs: Requires[];
}

/** A choice's label for pick `id`, or the id itself. */
const pickLabel = (def: SettingDef, id: string) =>
  (def.kind.type === "choice"
    ? def.kind.options.find((o) => o.id === id)?.label
    : undefined) ?? id;

/** One requirement as words. Alone: "Needs Other on first" or "Off with
 * Other: Pick". Among several: "Other on", "Other not Pick". Either way a
 * starting inventory's: "Other holding word". */
function Need({ needs, alone }: { needs: Requires; alone: boolean }) {
  const needed = useConfig((s) => s.schema.find((d) => d.id === needs.id));
  if (!needed) return null;
  const link = <SettingLink def={needed} />;
  if (needs.holds !== null) {
    return (
      <>
        {alone && "Needs "}
        {link} holding {needs.holds}
      </>
    );
  }
  // A switch's base pick is it off: what it needs is it on.
  const base =
    needed.kind.type === "choice" && isSwitch(needed) && needed.kind.off;
  if (needs.not !== null && needs.not !== base) {
    const pick = pickLabel(needed, needs.not);
    return alone ? (
      <>
        Off with {link}: {pick}
      </>
    ) : (
      <>
        {link} not {pick}
      </>
    );
  }
  return alone ? <>Needs {link} on first</> : <>{link} on</>;
}

/** What a setting that does nothing yet waits on, under it. */
function Needs({ needs }: NeedsProps) {
  const alone = needs.length === 1;
  return (
    <Hint icon={Lock}>
      {!alone && "Needs one of: "}
      {needs.map((n, i) => (
        <Fragment key={`${n.id}-${n.not}-${n.holds}`}>
          {i > 0 && ", or "}
          <Need needs={n} alone={alone} />
        </Fragment>
      ))}
    </Hint>
  );
}

/** "Not in AP: Key rings, Keysanity", under a choice for each reason the
 * Archipelago world leaves some of its picks out. */
function HeldPicks({ def }: SettingRowProps) {
  return heldPicks(def).map(([mark, labels]) => (
    <p
      key={mark.why}
      className="mt-1.5 flex items-center gap-1.5 text-ink-faint text-xs"
    >
      <ApBadge mark={mark} />
      {labels.join(", ")}
    </p>
  ));
}

/** The row around a setting's control, inside its request. */
function SettingRowFrame({ def }: SettingRowProps) {
  const parent = useLockedBy(def);
  const pick = useDraft((s) =>
    pickWord(def, forcedPick(def, s.config.settings, s.schema)),
  );
  const needs = useUnmet(def);
  const schema = useConfig((s) => s.schema);
  const forced = useMemo(() => affects(def, schema), [def, schema]);
  const changed = useDrifted(def.id);
  return (
    <Row
      id={controlId(def)}
      label={def.label}
      description={def.description}
      experimental={def.experimental}
      changed={changed}
      locked={parent !== undefined || needs !== undefined}
      archipelago={def.archipelago}
      under={
        <>
          <HeldPicks def={def} />
          {parent && <LockedBy parent={parent} pick={pick} />}
          {needs && <Needs needs={needs} />}
          {forced.length > 0 && <Affects forced={forced} />}
        </>
      }
    >
      {changed && <ResetSetting def={def} />}
      <SettingControl def={def} />
    </Row>
  );
}

/** Puts a setting back to what drift measures from: the last seed's
 * value, or its default. Shows on hover or focus. */
function ResetSetting({ def }: SettingRowProps) {
  const { run } = useRequest();
  const base = useDriftSettings();
  const from = useDriftFrom();
  const value = base[def.id] as Patch[string];
  return (
    <span className="opacity-0 transition-opacity duration-(--duration-fast) focus-within:opacity-100 group-hover/row:opacity-100">
      <TipButton
        label={`Reset ${def.label}`}
        tip={
          from === DEFAULTS_FROM
            ? "Back to its default"
            : `Back to ${from}'s value`
        }
        variant="ghost"
        onClick={() => run(() => changeDraft({ [def.id]: value }))}
      >
        <RotateCcw />
      </TipButton>
    </span>
  );
}

/** Props for {@link NumberControl}. */
interface NumberControlProps {
  def: SettingDef;
  kind: Extract<SettingDef["kind"], { type: "number" }>;
  value: number;
  disabled: boolean;
  onCommit: (value: number) => void;
}

/** `value` on the steps of `kind`, inside its range. */
const onStep = (
  value: number,
  { min, max, step }: NumberControlProps["kind"],
) =>
  Math.min(max, Math.max(min, min + Math.round((value - min) / step) * step));

/** A number setting's slider and box. Both show the value while it moves,
 * and save it once: when the slider is let go, or the box is left or
 * Enter pressed. A typed value lands on the nearest step. */
function NumberControl({
  def,
  kind,
  value,
  disabled,
  onCommit,
}: NumberControlProps) {
  const [moving, setMoving] = useState(value);
  const [typed, setTyped] = useState(String(value));
  useEffect(() => {
    setMoving(value);
    setTyped(String(value));
  }, [value]);
  const commit = (n: number) => {
    const next = onStep(n, kind);
    setMoving(next);
    setTyped(String(next));
    if (next !== value) onCommit(next);
  };
  return (
    <div className="flex w-56 items-center gap-3">
      <Slider
        aria-labelledby={labelId(def)}
        min={kind.min}
        max={kind.max}
        step={kind.step}
        value={[moving]}
        disabled={disabled}
        onValueChange={([n = value]) => {
          setMoving(n);
          setTyped(String(n));
        }}
        onValueCommit={([n = value]) => commit(n)}
      />
      <Input
        id={controlId(def)}
        type="number"
        aria-labelledby={labelId(def)}
        boxClassName="w-20 shrink-0"
        min={kind.min}
        max={kind.max}
        step={kind.step}
        value={typed}
        disabled={disabled}
        onChange={(e) => setTyped(e.target.value)}
        onBlur={() => {
          const n = Number(typed);
          if (typed.trim() === "" || Number.isNaN(n)) setTyped(String(value));
          else commit(n);
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter") e.currentTarget.blur();
        }}
      />
    </div>
  );
}

/** The one place a setting's kind becomes its control: a switch, options in
 * place, a select, or a slider with a number box. */
function SettingControl({ def }: SettingRowProps) {
  const { run } = useRequest();
  const on = useDraft((s) => isOn(def, s.config.settings, s.schema));
  const value = useDraft((s) => chosen(def, s.config.settings)?.id);
  const locked = useLockedBy(def) !== undefined;
  const forced = useDraft(
    (s) => forcedPick(def, s.config.settings, s.schema)?.id,
  );
  const off = useUnmet(def) !== undefined;
  // Unmet, a setting does nothing, so it shows off (no pick for a choice)
  // while its stored value waits for the setting it needs. Forced, it
  // shows the forced pick.
  const shown = forced ?? (off ? undefined : value);
  const number = useDraft((s) => numberOf(def, s.config.settings));
  const set = (value: boolean | number | string) =>
    run(() => changeDraft({ [def.id]: value }));
  const { kind } = def;
  if (kind.type === "toggle") {
    return (
      <Switch
        id={controlId(def)}
        checked={on && !off}
        disabled={locked || off}
        onCheckedChange={set}
      />
    );
  }
  // The starting inventory's grid draws on its own, on the group page.
  if (kind.type === "inventory") return null;
  if (kind.type === "number") {
    return (
      <NumberControl
        def={def}
        kind={kind}
        value={number ?? kind.default}
        disabled={off || locked}
        onCommit={set}
      />
    );
  }
  const control = controlFor(kind);
  if (control === "switch") {
    const base = kind.off ?? "";
    const turned = switchedOn(kind)?.id ?? "";
    return (
      <Switch
        id={controlId(def)}
        checked={shown !== undefined && shown !== base}
        disabled={off || locked}
        onCheckedChange={(checked) => set(checked ? turned : base)}
      />
    );
  }
  if (control === "segmented") {
    return (
      <Segmented
        id={controlId(def)}
        aria-labelledby={labelId(def)}
        options={kind.options}
        value={shown}
        disabled={off || locked}
        onValueChange={set}
      />
    );
  }
  return (
    <Select value={shown ?? ""} disabled={off || locked} onValueChange={set}>
      <SelectTrigger id={controlId(def)}>
        <SelectValue placeholder="Off" />
      </SelectTrigger>
      <SelectContent>
        {kind.options.map((o) => (
          <SelectItem
            key={o.id}
            value={o.id}
            hint={o.id === kind.default ? "default" : undefined}
          >
            {o.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}
