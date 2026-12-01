import { ChevronDown, ChevronRight, Circle, CircleCheck } from "lucide-react";
import { useState } from "react";
import type { Elsewhere, Stone } from "@/bindings";
import { type AreaHint, stoneText, unfoundFirst } from "@/checks/stones";
import { RequestError } from "@/components/request-error";
import { cellClass } from "@/components/styles";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { useRequest } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { cn } from "@/lib/utils";
import { readStone, useChecks } from "@/stores/checks";

/** A section's sticky heading over the areas, its text a button when it
 * folds. */
function Heading({
  text,
  folded,
  onFold,
}: {
  text: string;
  folded?: boolean;
  onFold?: () => void;
}) {
  const Chevron = folded ? ChevronRight : ChevronDown;
  return (
    <tr>
      <th
        colSpan={5}
        className="sticky top-8 z-1 bg-surface px-3 pt-3 pb-2 text-left font-normal"
      >
        {onFold ? (
          <button
            type="button"
            className="flex cursor-pointer items-center gap-1 font-semibold text-[13.5px]"
            aria-expanded={!folded}
            onClick={onFold}
          >
            <Chevron className="size-4" aria-hidden />
            {text}
          </button>
        ) : (
          <span className="font-semibold text-[13.5px]">{text}</span>
        )}
      </th>
    </tr>
  );
}

/** "Read it", or a read stone's "Mark unread", through the request around
 * it. A stone read in the game says so instead: its flag stays. */
export function ReadButton({ stone }: { stone: Stone }) {
  const reading = useRequest();
  if (stone.game)
    return <span className="text-ink-muted">Read in the game</span>;
  return (
    <Button
      size="sm"
      variant={stone.read ? "ghost" : "secondary"}
      disabled={reading.busy}
      onClick={() => reading.run(() => readStone(stone.name, !stone.read))}
    >
      {stone.read ? "Mark unread" : "Read it"}
    </Button>
  );
}

/** One stone's row: where it stands, then "Read it" or its hint. */
function StoneRow({ stone }: { stone: Stone }) {
  return (
    <RequestProvider>
      <tr className="transition-colors duration-(--duration-fast) hover:bg-surface-hover">
        <td className={cn(cellClass, "w-10 pr-0")}>
          {stone.read ? (
            <CircleCheck className="size-4 text-ap-ink" aria-label="read" />
          ) : (
            <Circle className="size-4 text-control-border" aria-hidden />
          )}
        </td>
        <td className={cellClass}>{stone.map}</td>
        <td className={cellClass}>
          {stone.hint ? (
            <span className="text-ap-ink">{stoneText(stone.hint)}</span>
          ) : (
            <ReadButton stone={stone} />
          )}
        </td>
        <td className={cn(cellClass, "text-ink-muted")}>
          <RequestError />
        </td>
        <td className={cn(cellClass, "w-12 text-right")}>
          {stone.read && <ReadButton stone={stone} />}
        </td>
      </tr>
    </RequestProvider>
  );
}

/** The seed's gossip stones, above the checks, folded until opened.
 * Nothing in a seed without stone hints. */
export function StoneRows() {
  const [stones] = useChecks.usePath("stones");
  const [folded, setFolded] = useState(true);
  if (stones.length === 0) return null;
  const read = stones.filter((s) => s.read).length;
  // By where each stands, so a place's stones sit together.
  const sorted = [...stones].sort((a, b) => a.map.localeCompare(b.map));
  return (
    <tbody className="group/area">
      <Heading
        text={`Gossip stones (${read} of ${stones.length} read)`}
        folded={folded}
        onFold={() => setFolded(!folded)}
      />
      {!folded && sorted.map((s) => <StoneRow key={s.name} stone={s} />)}
    </tbody>
  );
}

/** One of Link's items in another world: the item, where it is, found or
 * not. */
function ElsewhereRow({ row }: { row: Elsewhere }) {
  return (
    <tr
      className={cn(
        "transition-colors duration-(--duration-fast) hover:bg-surface-hover",
        row.found && "text-ink-faint",
      )}
    >
      <td className={cn(cellClass, "w-10 pr-0")}>
        {row.found ? (
          <CircleCheck className="size-4 text-primary" aria-label="found" />
        ) : (
          <Circle className="size-4 text-control-border" aria-hidden />
        )}
      </td>
      <td
        className={cn(
          cellClass,
          row.found && "line-through decoration-line-strong",
        )}
      >
        {row.item}
      </td>
      <td className={cellClass} colSpan={3}>
        {`${row.player}'s world: ${row.location}`}
      </td>
    </tr>
  );
}

/** The room's hints at Link's items in other worlds, above the checks.
 * Nothing until there are any. */
export function ElsewhereRows() {
  const [elsewhere] = useChecks.usePath("elsewhere");
  if (elsewhere.length === 0) return null;
  const found = elsewhere.filter((e) => e.found).length;
  return (
    <tbody className="group/area">
      <Heading
        text={`Your items elsewhere (${found} of ${elsewhere.length} found)`}
      />
      {unfoundFirst(elsewhere).map((e) => (
        <ElsewhereRow key={`${e.player} ${e.location}`} row={e} />
      ))}
    </tbody>
  );
}

/** The read stones' hints at an area, on its heading. */
export function AreaPills({ hints }: { hints: AreaHint[] }) {
  return hints.map((h, i) => (
    <Badge
      // biome-ignore lint/suspicious/noArrayIndexKey: two spots may hold one item
      key={`${h.item} ${i}`}
      variant="ap"
      className={cn(h.done && "line-through")}
      aria-label={h.done ? `Hinted: ${h.item}, found` : undefined}
    >
      Hinted: {h.item}
    </Badge>
  ));
}
