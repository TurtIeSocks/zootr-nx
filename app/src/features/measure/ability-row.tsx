import { Ruler } from "lucide-react";
import type { ComponentProps } from "react";
import type { Ability, Against } from "@/bindings";
import { Tip } from "@/components/tip";
import { Badge } from "@/components/ui/badge";
import { crosses, metres, type Verdict, verdict } from "@/lib/measure";
import { cn } from "@/lib/utils";
import { useAge, useDistance, useMeasure } from "@/stores/measure";
import { useUi } from "@/stores/ui";

/** What of the distance a reach is compared with. */
const AGAINST: Record<Against, string> = {
  gap: "flat",
  leap: "flat",
  flat: "flat",
  up: "up",
  down: "down",
  straight: "straight",
  water: "in water",
};

/** Each verdict's words, its color, and what it means. */
const SAID: Record<
  Verdict,
  {
    label: string;
    variant: ComponentProps<typeof Badge>["variant"];
    tip: string;
  }
> = {
  reaches: { label: "Reaches", variant: "green", tip: "Within its reach" },
  close: {
    label: "Close",
    variant: "gold",
    tip: "Within its reach, past what logic counts on",
  },
  short: { label: "Falls short", variant: "danger", tip: "Past its reach" },
  unknown: {
    label: "Can't say",
    variant: "default",
    tip: "Its reach wasn't measured over a height like this one",
  },
};

/** How far `ability` reaches, and which way. */
function reachOf({ reach, counts, against, drop, height }: Ability) {
  if (reach === null) return "Not measured";
  // From his hand, where a measurement ends at his feet.
  const about = height ? "about " : "";
  const over =
    against === "leap" && drop !== null ? ` over a ${metres(drop)} drop` : "";
  const less = counts !== null ? `, logic counts ${metres(counts)}` : "";
  return `${about}${metres(reach)} ${AGAINST[against]}${over}${less}`;
}

/** Props for {@link AbilityRow}. */
interface AbilityRowProps {
  /** Its place in the list. */
  at: number;
}

/** One ability: its name, its reach, and what that makes of the
 * measurement. */
export function AbilityRow({ at }: AbilityRowProps) {
  const age = useAge();

  const ability = useMeasure((s) => s.rows?.[age][at]);

  if (!ability) return null;

  return (
    <li className="flex items-center gap-2 px-3 py-1.5 text-[13px]">
      {crosses(ability) ? (
        <TickToggle ability={ability} />
      ) : (
        <Named ability={ability} />
      )}
      <Said ability={ability} />
    </li>
  );
}

/** An ability's name and its reach. */
function Named({ ability }: { ability: Ability }) {
  return (
    <span className="min-w-0 flex-1">
      <span className="block truncate">{ability.name}</span>
      <span className="block text-ink-faint text-xs tabular-nums">
        {reachOf(ability)}
      </span>
    </span>
  );
}

/** Marks an ability's reach along the measurement on the map, or takes the
 * mark off. */
function TickToggle({ ability }: { ability: Ability }) {
  const { id } = ability;

  const on = useUi((s) => s.measureTicks.includes(id));

  return (
    <Tip tip={on ? "Marked on the map" : "Mark it on the map"} lazy>
      <button
        type="button"
        aria-pressed={on}
        className="flex min-w-0 flex-1 cursor-pointer items-center gap-2 text-left"
        onClick={() =>
          useUi.setPath("measureTicks", (ids) =>
            on ? ids.filter((i) => i !== id) : [...ids, id],
          )
        }
      >
        <Named ability={ability} />
        <Ruler
          className={cn("size-3.5", on ? "text-ink" : "text-ink-faint/40")}
        />
      </button>
    </Tip>
  );
}

/** The verdict on the measurement, once there's one to give. */
function Said({ ability }: { ability: Ability }) {
  const d = useDistance();

  const said = d && verdict(ability, d);

  if (!said) return null;

  const { label, variant, tip } = SAID[said];
  const blind = said === "unknown" && d.rise === null;

  return (
    <Tip tip={blind ? "The map says nothing of heights" : tip}>
      <Badge variant={variant}>{label}</Badge>
    </Tip>
  );
}
