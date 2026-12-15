import type { Row } from "@/bindings";
import { usePanel } from "@/features/map-view/panel-store";
import { areaOf, placeOf } from "@/lib/checks/rows";
import { chainText } from "@/lib/map/chain";
import { GLOW_NOTES } from "@/lib/spoiler/glow";
import { itemOf } from "@/lib/spoiler/rows";
import { cn } from "@/lib/utils";
import { useBench } from "@/stores/bench";

/** How a check reads in a chain: what it holds, and where. */
const nameOf = (r: Row) => `${itemOf(r.spot)} (${areaOf(r)}, ${placeOf(r)})`;

/** The picked check's chain as text, on the Dev map's card: a line for each
 * thing that opened it, from the first check on to this one, events by
 * name. It subscribes to whether the chain has this check and whether this
 * is the bench's map. */
export function ChainText({ hash }: { hash: string }) {
  const has = useBench((s) => s.chain.some((o) => o.check === hash));

  const bench = usePanel((s) => s.bench);

  if (!bench || !has) return null;

  return (
    <section aria-label="Chain" className="border-line border-t px-3 py-2">
      <h3 className="mb-1 font-medium text-xs">Opened by</h3>
      <ChainLines hash={hash} />
    </section>
  );
}

/** The chain's lines, read from the rows. It subscribes to the chain and
 * the rows. */
function ChainLines({ hash }: { hash: string }) {
  const chain = useBench((s) => s.chain);

  const all = usePanel((s) => s.all);

  const rows = new Map(all.map((r) => [r.spot.hash, r]));
  const lines = chainText(chain, hash, (h) => {
    const row = rows.get(h);
    return row ? nameOf(row) : h;
  });

  return (
    <ul className="flex flex-col gap-1 text-xs">
      {lines.map((l) => (
        <li
          key={`${l.glow}-${l.text}`}
          data-glow={l.glow}
          className={cn(
            "border-l-2 border-gold pl-2",
            l.glow === "any" && "border-dashed",
          )}
        >
          <span className="sr-only">{GLOW_NOTES[l.glow]}: </span>
          <span>{l.text}</span>
        </li>
      ))}
    </ul>
  );
}
