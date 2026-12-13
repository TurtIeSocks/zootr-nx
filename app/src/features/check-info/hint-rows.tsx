import { Circle, CircleCheck } from "lucide-react";
import type { Elsewhere, Stone } from "@/bindings";
import { cellClass } from "@/components/styles";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import type { TrProps } from "@/features/check-info/table";
import { type AreaHint, stoneText } from "@/lib/checks/stones";
import { useRequest } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { cn } from "@/lib/utils";
import { readStone } from "@/stores/checks";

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

/** One stone's row: where it stands, then "Read it" or its hint. `tr` is
 * what the list puts on each row. */
export function StoneRow({ stone, ...tr }: { stone: Stone } & TrProps) {
  return (
    <RequestProvider>
      <tr
        {...tr}
        className="transition-colors duration-(--duration-fast) hover:bg-surface-hover"
      >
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
        <td className={cellClass} />
        <td className={cn(cellClass, "w-12 text-right")}>
          {stone.read && <ReadButton stone={stone} />}
        </td>
      </tr>
    </RequestProvider>
  );
}

/** One of Link's items in another world: the item, where it is, found or
 * not. */
export function ElsewhereRow({ row, ...tr }: { row: Elsewhere } & TrProps) {
  return (
    <tr
      {...tr}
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
