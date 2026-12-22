import type { Requires, SettingDef } from "@/bindings";
import { useWaiting } from "@/lib/setting";
import { Needs } from "@/routes/settings/needs";

/** Props for {@link WaitingPicks}. */
interface WaitingPicksProps {
  def: SettingDef;
}

/** "Stone, Medallion: Off with Other: Pick", under a choice for each thing
 * some of its picks wait on. Subscribes to which wait. */
export function WaitingPicks({ def }: WaitingPicksProps) {
  const waiting = useWaiting(def).split(" ");

  if (def.kind.type !== "choice") return null;

  const by = new Map<string, [Requires[], string[]]>();
  for (const o of def.kind.options) {
    if (!waiting.includes(o.id)) continue;
    const key = o.requires.map((r) => Object.values(r).join()).join(" ");
    by.set(key, [o.requires, [...(by.get(key)?.[1] ?? []), o.label]]);
  }

  return [...by].map(([key, [needs, picks]]) => (
    <Needs key={key} needs={needs} picks={picks} />
  ));
}
