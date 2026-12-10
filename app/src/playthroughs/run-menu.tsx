import { Menu } from "lucide-react";
import { useState } from "react";
import { commands, type RunRow } from "@/bindings";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { call, message } from "@/lib/api";
import { toast } from "@/lib/toast";
import { FavoriteDialog } from "@/play/run-settings";
import { ChangeSeedDialog } from "@/playthroughs/change-seed-dialog";
import { NewRunDialog } from "@/playthroughs/new-run-dialog";
import { DeleteDialog, TargetDialog } from "@/playthroughs/run-dialogs";
import { reinstallRun } from "@/stores/run-play";

/** Props for {@link RunMenu}. */
interface RunMenuProps {
  row: RunRow;
  /** Where the button sits. */
  className?: string;
  /** Offers the whole menu, as the run's own page does: favorites, a new
   * playthrough from it, its target, its save folder and Change seed. */
  moves?: boolean;
}

/** The dialogs the menu opens. */
type Dialog = "favorite" | "new" | "target" | "seed" | "delete";

/** A run's menu. On its page: Save settings as favorite, New playthrough
 * with these, Change target (until it starts), Open save folder, then
 * Change seed once it has a seed. Delete everywhere. Each asks in a dialog of
 * its own. */
export function RunMenu({ row, className, moves = false }: RunMenuProps) {
  const [dialog, setDialog] = useState<Dialog>();
  const close = () => setDialog(undefined);
  const started = row.state === "started";
  const seeded = row.state !== "new";
  const reveal = () =>
    call(commands.runReveal(row.run.id)).catch((e) => toast.error(message(e)));
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button
            variant={moves ? "secondary" : "ghost"}
            size={moves ? "icon-lg" : "icon-sm"}
            aria-label={`${row.run.name} menu`}
            className={className}
          >
            <Menu />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          {moves && (
            <>
              <DropdownMenuItem onSelect={() => setDialog("favorite")}>
                Save settings as favorite…
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={() => setDialog("new")}>
                New playthrough with these…
              </DropdownMenuItem>
              {!started && (
                <DropdownMenuItem onSelect={() => setDialog("target")}>
                  Change target…
                </DropdownMenuItem>
              )}
              <DropdownMenuItem onSelect={() => void reveal()}>
                Open save folder
              </DropdownMenuItem>
              {seeded && (
                <DropdownMenuItem
                  onSelect={() => void reinstallRun(row.run.id)}
                >
                  Reinstall with this app
                </DropdownMenuItem>
              )}
              <DropdownMenuSeparator />
              {seeded && (
                <DropdownMenuItem
                  variant="destructive"
                  onSelect={() => setDialog("seed")}
                >
                  Change seed…
                </DropdownMenuItem>
              )}
            </>
          )}
          <DropdownMenuItem
            variant="destructive"
            onSelect={() => setDialog("delete")}
          >
            Delete…
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      {moves && (
        <>
          <FavoriteDialog open={dialog === "favorite"} onClose={close} />
          <NewRunDialog
            open={dialog === "new"}
            onClose={close}
            from={row.run.id}
          />
          <TargetDialog row={row} open={dialog === "target"} onClose={close} />
          <ChangeSeedDialog
            row={row}
            open={dialog === "seed"}
            onClose={close}
          />
        </>
      )}
      <DeleteDialog row={row} open={dialog === "delete"} onClose={close} />
    </>
  );
}
