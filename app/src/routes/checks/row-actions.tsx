import { Ellipsis } from "lucide-react";
import type { Row } from "@/bindings";
import { Tip } from "@/components/tip";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { nameOf } from "@/lib/checks/rows";
import { useActions } from "@/routes/checks/use-actions";

/** Props for the components that show one check's actions. */
interface ActionsProps {
  row: Row;
}

/** A row's actions: icon buttons across the row where the list is wide
 * enough, else one menu. Both are drawn, and the list's width picks one
 * (a container query), so a resize needs no redraw. */
export function RowActions({ row }: ActionsProps) {
  return (
    <>
      <InlineActions row={row} />
      <span className="@4xl:hidden">
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button
              size="icon-sm"
              variant="ghost"
              aria-label={`Mark ${nameOf(row)}`}
            >
              <Ellipsis />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <MenuItems row={row} />
          </DropdownMenuContent>
        </DropdownMenu>
      </span>
    </>
  );
}

/** The actions as icon buttons, through the row's request. */
function InlineActions({ row }: ActionsProps) {
  const actions = useActions(row);

  return (
    <span className="hidden justify-end gap-0.5 @4xl:flex">
      {actions
        .filter((a) => !a.menuOnly)
        .map((a) => (
          <Tip key={a.label} tip={a.label.replace("…", "")}>
            <Button
              size="icon-sm"
              variant="ghost"
              aria-label={a.aria}
              className="text-ink-faint group-focus-within:text-ink group-hover:text-ink"
              onClick={a.run}
            >
              <a.icon />
            </Button>
          </Tip>
        ))}
    </span>
  );
}

/** The menu's actions, through the row's request. Drawn only while the
 * menu is open. */
function MenuItems({ row }: ActionsProps) {
  const actions = useActions(row);

  return actions.map((a) => (
    <DropdownMenuItem key={a.label} onSelect={a.run}>
      {a.label}
    </DropdownMenuItem>
  ));
}
