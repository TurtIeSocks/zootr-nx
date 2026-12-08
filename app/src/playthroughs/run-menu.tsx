import { Ellipsis } from "lucide-react";
import { useState } from "react";
import type { RunRow } from "@/bindings";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import {
  DeleteDialog,
  RenameDialog,
  TargetDialog,
} from "@/playthroughs/run-dialogs";

/** Props for {@link RunMenu}. */
interface RunMenuProps {
  row: RunRow;
  /** Where the button sits. */
  className?: string;
  /** Offers Change Target too. */
  moves?: boolean;
}

/** A run's menu: Rename, Change Target when it moves, and Delete, each in a
 * dialog of its own. */
export function RunMenu({ row, className, moves = false }: RunMenuProps) {
  const [dialog, setDialog] = useState<"rename" | "target" | "delete">();
  const close = () => setDialog(undefined);
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={`${row.run.name} menu`}
            className={className}
          >
            <Ellipsis />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          <DropdownMenuItem onSelect={() => setDialog("rename")}>
            Rename
          </DropdownMenuItem>
          {moves && (
            <DropdownMenuItem onSelect={() => setDialog("target")}>
              Change Target
            </DropdownMenuItem>
          )}
          <DropdownMenuItem onSelect={() => setDialog("delete")}>
            Delete
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <RenameDialog row={row} open={dialog === "rename"} onClose={close} />
      {moves && (
        <TargetDialog row={row} open={dialog === "target"} onClose={close} />
      )}
      <DeleteDialog row={row} open={dialog === "delete"} onClose={close} />
    </>
  );
}
