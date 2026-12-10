import { Circle, CircleCheck, Ellipsis } from "lucide-react";
import type { DoorRow } from "@/bindings";
import { KINDS, targetName } from "@/checks/doors";
import type { TrProps } from "@/checks/table";
import { cellClass } from "@/components/styles";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { useRequest } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { cn } from "@/lib/utils";
import { pick } from "@/stores/checks";

/** Props for the components that show one door. */
interface DoorProps {
  door: DoorRow;
  doors: DoorRow[];
}

/** Guess where a door leads, or clear the guess. With more than one kind
 * shuffled, each kind's targets sit in a submenu of their own. */
function PickMenu({ door, doors }: DoorProps) {
  const picking = useRequest();
  const choose = (target: string | null) =>
    picking.run(() => pick(door.id, target));
  const items = (of: DoorRow[]) =>
    of.map((d) => (
      <DropdownMenuItem key={d.id} onSelect={() => choose(d.id)}>
        {d.label}
      </DropdownMenuItem>
    ));
  const kinds = KINDS.map(
    ([kind, name]) => [name, doors.filter((d) => d.kind === kind)] as const,
  ).filter(([, of]) => of.length > 0);
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button size="icon-sm" variant="ghost" aria-label={`Pick ${door.name}`}>
          <Ellipsis />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        {kinds.length === 1
          ? items(doors)
          : kinds.map(([name, of]) => (
              <DropdownMenuSub key={name}>
                <DropdownMenuSubTrigger>{name}</DropdownMenuSubTrigger>
                <DropdownMenuSubContent className="max-h-96 overflow-y-auto">
                  {items(of)}
                </DropdownMenuSubContent>
              </DropdownMenuSub>
            ))}
        {door.pick && (
          <DropdownMenuItem onSelect={() => choose(null)}>
            Clear Pick
          </DropdownMenuItem>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/** Where a door leads: found, guessed, or `?`. */
function Behind({ door, doors }: DoorProps) {
  if (door.found) return <>{targetName(doors, door.found)}</>;
  if (door.pick)
    return (
      <span className="text-ink-muted italic">
        {targetName(doors, door.pick)}
      </span>
    );
  return <span className="text-ink-faint">?</span>;
}

/** A door's row, with its own request for picking. A found door can't be
 * picked. */
export function EntranceRow({ door, doors, ...tr }: DoorProps & TrProps) {
  return (
    <RequestProvider>
      <tr
        {...tr}
        className="transition-colors duration-(--duration-fast) hover:bg-surface-hover"
      >
        <td className={cn(cellClass, "w-10 pr-0")}>
          {door.found ? (
            <CircleCheck className="size-4 text-primary" aria-label="found" />
          ) : (
            <Circle className="size-4 text-control-border" aria-hidden />
          )}
        </td>
        <td className={cellClass}>{door.name}</td>
        <td className={cellClass}>
          <Behind door={door} doors={doors} />
        </td>
        <td className={cellClass} />
        <td className={cn(cellClass, "w-12 text-right")}>
          {!door.found && <PickMenu door={door} doors={doors} />}
        </td>
      </tr>
    </RequestProvider>
  );
}
