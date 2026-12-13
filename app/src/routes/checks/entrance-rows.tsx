import { Circle, CircleCheck, Ellipsis } from "lucide-react";
import type { DoorRow } from "@/bindings";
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
import type { TrProps } from "@/features/check-info";
import { useRequest } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { cn } from "@/lib/utils";
import { KINDS, targetName } from "@/routes/checks/doors";
import { pick, useChecks } from "@/stores/checks";

/** Props for the components that show one door. */
interface DoorProps {
  door: DoorRow;
}

/** Props for {@link PickItems}. */
interface PickItemsProps extends DoorProps {
  choose: (target: string | null) => Promise<unknown> | undefined;
}

/** The menu's targets: each kind's in a submenu of its own when more than
 * one is shuffled. Drawn only while the menu is open, so only then does a
 * row read every door. */
function PickItems({ door, choose }: PickItemsProps) {
  const doors = useChecks((s) => s.doors);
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
    <>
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
    </>
  );
}

/** Guess where a door leads, or clear the guess. */
function PickMenu({ door }: DoorProps) {
  const picking = useRequest();
  const choose = (target: string | null) =>
    picking.run(() => pick(door.id, target));
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button size="icon-sm" variant="ghost" aria-label={`Pick ${door.name}`}>
          <Ellipsis />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <PickItems door={door} choose={choose} />
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/** Where a door leads: found, guessed, or `?`. */
function Behind({ door }: DoorProps) {
  const target = door.found ?? door.pick;
  const name = useChecks((s) => (target ? targetName(s.doors, target) : ""));
  if (door.found) return <>{name}</>;
  if (door.pick) return <span className="text-ink-muted italic">{name}</span>;
  return <span className="text-ink-faint">?</span>;
}

/** A door's row, with its own request for picking. A found door can't be
 * picked. */
export function EntranceRow({ door, ...tr }: DoorProps & TrProps) {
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
          <Behind door={door} />
        </td>
        <td className={cellClass} />
        <td className={cn(cellClass, "w-12 text-right")}>
          {!door.found && <PickMenu door={door} />}
        </td>
      </tr>
    </RequestProvider>
  );
}
