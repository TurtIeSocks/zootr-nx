import { Lock } from "lucide-react";
import { Fragment } from "react";
import type { Requires, SettingDef } from "@/bindings";
import { isSwitch, RANDOMIZER } from "@/lib/settings";
import { Hint } from "@/routes/settings/hint";
import { SettingLink } from "@/routes/settings/setting-link";
import { useConfig } from "@/stores/config";

/** Props for {@link Needs}. */
interface NeedsProps {
  /** What the greyed-out setting waits on, any one of it. */
  needs: Requires[];
  /** The labels of the options that wait, when it's not the whole
   * setting. */
  picks?: string[];
}

/** What a setting, or some of its picks, that does nothing yet waits on,
 * under it. */
export function Needs({ needs, picks }: NeedsProps) {
  const alone = needs.length === 1;

  return (
    <Hint icon={Lock}>
      {picks && `${picks.join(", ")}: `}
      {!alone && "Needs one of: "}
      {needs.map((n, i) => (
        <Fragment key={`${n.id}-${n.not}-${n.is}-${n.holds}`}>
          {i > 0 && ", or "}
          <Need needs={n} alone={alone} />
        </Fragment>
      ))}
    </Hint>
  );
}

/** A choice's label for pick `id`, or the id itself. */
const pickLabel = (def: SettingDef, id: string) =>
  (def.kind.type === "choice"
    ? def.kind.options.find((o) => o.id === id)?.label
    : undefined) ?? id;

/** One requirement as words. Alone: "Needs Other on first", "Needs Other:
 * Pick" or "Off with Other: Pick". Among several: "Other on", "Other: Pick",
 * "Other not Pick". Either way a starting inventory's: "Other holding word". A randomizer is no setting, so
 * it has no link. */
function Need({ needs, alone }: { needs: Requires; alone: boolean }) {
  const needed = useConfig((s) => s.schema.find((d) => d.id === needs.id));

  if (needs.id === RANDOMIZER) {
    return alone ? "Needs a randomizer" : "a randomizer";
  }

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

  if (needs.is !== null) {
    return (
      <>
        {alone && "Needs "}
        {link}: {pickLabel(needed, needs.is)}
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
