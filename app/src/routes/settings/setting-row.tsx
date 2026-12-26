import { Link2, RotateCcw } from "lucide-react";
import { Fragment, memo } from "react";
import type { SettingDef } from "@/bindings";
import { ApBadge, Row } from "@/components/row";
import { TipButton } from "@/components/tip-button";
import { useRun } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import {
  controlId,
  heldPicks,
  useLockedBy,
  useRowLabel,
  useTucked,
  useUnmet,
} from "@/lib/setting";
import { affects, forcedPick, type Patch, pickWord } from "@/lib/settings";
import { cn } from "@/lib/utils";
import { Hint } from "@/routes/settings/hint";
import { LockedBy } from "@/routes/settings/locked-by";
import { Needs } from "@/routes/settings/needs";
import { SettingControl } from "@/routes/settings/setting-control";
import { SettingLink } from "@/routes/settings/setting-link";
import { WaitingPicks } from "@/routes/settings/waiting-picks";
import { useConfig } from "@/stores/config";
import { changeDraft, useDraft } from "@/stores/draft";
import {
  DEFAULTS_FROM,
  useDrifted,
  useDriftFrom,
  useDriftSettings,
} from "@/stores/scope-drift";

/** Props for {@link SettingRow}. */
interface SettingRowProps {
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

/** The row around a setting's control, inside its request. */
function SettingRowFrame({ def }: SettingRowProps) {
  const label = useRowLabel(def);
  const parent = useLockedBy(def);
  const needs = useUnmet(def);
  const changed = useDrifted(def.id);

  return (
    <Row
      id={controlId(def)}
      label={label}
      description={def.description}
      experimental={def.experimental}
      changed={changed}
      locked={parent !== undefined || needs !== undefined}
      archipelago={def.archipelago}
      under={
        <>
          <HeldPicks def={def} />
          {parent && <PickedLock def={def} parent={parent} />}
          {needs ? <Needs needs={needs} /> : <WaitingPicks def={def} />}
          <Affects def={def} />
        </>
      }
    >
      {changed && <ResetSetting def={def} />}
      <SettingControl def={def} />
    </Row>
  );
}

/** "On because of Parent", or "Pick because of Parent" for a choice, under
 * a locked setting. One that locks itself is on in every randomizer.
 * Subscribes to the pick its parent forces. */
function PickedLock({ def, parent }: PickedLockProps) {
  const pick = useDraft((s) =>
    pickWord(def, forcedPick(def, s.config.settings, s.schema)),
  );

  if (parent.id === def.id) {
    return <Hint icon={Link2}>On in every randomizer</Hint>;
  }

  return <LockedBy parent={parent} pick={pick} />;
}

/** Props for {@link PickedLock}. */
interface PickedLockProps extends SettingRowProps {
  /** The setting that forces this one on. */
  parent: SettingDef;
}

/** "Affects Other, Another", under a choice whose picks force others,
 * whatever it's picked now. Subscribes to the schema, and is memoized so
 * the row's own redraws (its lock, needs, drift) skip the search. */
const Affects = memo(function Affects({ def }: SettingRowProps) {
  const schema = useConfig((s) => s.schema);

  const forced = affects(def, schema);

  if (forced.length === 0) return null;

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
});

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

/** Puts a setting back to what drift measures from: the last seed's
 * value, or its default. Shows on hover or focus. */
function ResetSetting({ def }: SettingRowProps) {
  const run = useRun();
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
