import { Menu, Play, Share2 } from "lucide-react";
import { useState } from "react";
import { commands, type RunRow } from "@/bindings";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import {
  FavoriteDialog,
  PlayDialogs,
  SHARE_ORDER,
  usePlay,
  usePlayBlocked,
  useShareOptions,
} from "@/features/generate";
import { ChangeSeedDialog } from "@/features/runs/change-seed-dialog";
import { DeleteDialog } from "@/features/runs/delete-dialog";
import { EditDialog } from "@/features/runs/edit-dialog";
import { NewRunDialog } from "@/features/runs/new-run-dialog";
import { RestoreDialog } from "@/features/runs/restore-dialog";
import { TargetDialog } from "@/features/runs/target-dialog";
import { call, message } from "@/lib/api";
import { useBusy } from "@/lib/request";
import { RequestProvider } from "@/lib/request-provider";
import { ScopeContext, scopeOf } from "@/lib/scope";
import { toast } from "@/lib/toast";
import { reinstallRun } from "@/stores/run-play";
import { useSeeds } from "@/stores/seeds";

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
type Dialog =
  "favorite" | "new" | "target" | "edit" | "seed" | "restore" | "delete";

/** A run's menu. On its page: Save settings as favorite, New playthrough
 * with these, Change target (until it starts), Open save folder, then
 * Change seed once it has a seed. On Home's row: Play or Continue, Share,
 * Edit and Change seed. Restore a save and Delete everywhere. Each asks in a dialog of its
 * own. */
export function RunMenu(props: RunMenuProps) {
  // Whoever draws it, what it asks of the draft (Play's drift) is the
  // run's own.
  return (
    <ScopeContext.Provider value={scopeOf(props.row.run.id)}>
      <RequestProvider>
        <RunMenuItems {...props} />
      </RequestProvider>
    </ScopeContext.Provider>
  );
}

/** {@link RunMenu}'s buttons, items and dialogs. */
function RunMenuItems({ row, className, moves = false }: RunMenuProps) {
  const [dialog, show] = useState<Dialog>();
  // The dialogs opened so far: each mounts when first opened, and stays to
  // fade out and keep what it holds.
  const [opened, setOpened] = useState<readonly Dialog[]>([]);

  const setDialog = (d: Dialog) => {
    show(d);
    setOpened((o) => (o.includes(d) ? o : [...o, d]));
  };
  const close = () => show(undefined);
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
            size={moves ? "icon" : "icon-sm"}
            aria-label={`${row.run.name} menu`}
            className={className}
          >
            <Menu />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          {moves ? (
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
            </>
          ) : (
            <>
              {seeded && <PlayItem row={row} />}
              <ShareSub row={row} />
              <DropdownMenuItem onSelect={() => setDialog("edit")}>
                Edit…
              </DropdownMenuItem>
            </>
          )}
          {seeded && (
            <DropdownMenuItem
              variant={moves ? "destructive" : "default"}
              onSelect={() => setDialog("seed")}
            >
              Change seed…
            </DropdownMenuItem>
          )}
          {seeded && (
            <DropdownMenuItem onSelect={() => setDialog("restore")}>
              Restore a save…
            </DropdownMenuItem>
          )}
          {!moves && <DropdownMenuSeparator />}
          <DropdownMenuItem
            variant="destructive"
            onSelect={() => setDialog("delete")}
          >
            Delete…
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      {moves && opened.includes("favorite") && (
        <FavoriteDialog open={dialog === "favorite"} onClose={close} />
      )}
      {moves && opened.includes("new") && (
        <NewRunDialog
          open={dialog === "new"}
          onClose={close}
          from={row.run.id}
        />
      )}
      {moves && opened.includes("target") && (
        <TargetDialog row={row} open={dialog === "target"} onClose={close} />
      )}
      {!moves && opened.includes("edit") && (
        <EditDialog row={row} open={dialog === "edit"} onClose={close} />
      )}
      {opened.includes("seed") && (
        <ChangeSeedDialog row={row} open={dialog === "seed"} onClose={close} />
      )}
      {opened.includes("restore") && (
        <RestoreDialog row={row} open={dialog === "restore"} onClose={close} />
      )}
      {opened.includes("delete") && (
        <DeleteDialog row={row} open={dialog === "delete"} onClose={close} />
      )}
      <PlayDialogs row={row} owner="menu" />
    </>
  );
}

/** The Share submenu: each way to share the run, as the page's Share
 * button lists them. */
function ShareSub({ row }: { row: RunRow }) {
  return (
    <DropdownMenuSub>
      <DropdownMenuSubTrigger>
        <Share2 />
        Share
      </DropdownMenuSubTrigger>
      <DropdownMenuSubContent>
        <ShareItems row={row} />
      </DropdownMenuSubContent>
    </DropdownMenuSub>
  );
}

/** The Share submenu's items. Subscribes to what each way to share needs. */
function ShareItems({ row }: { row: RunRow }) {
  const { options } = useShareOptions(row);

  return SHARE_ORDER.map((to) => {
    const { icon: Icon, label, why, act } = options[to];
    return (
      <DropdownMenuItem key={to} disabled={why !== false} onSelect={act}>
        <Icon />
        {label}
      </DropdownMenuItem>
    );
  });
}

/** The menu's Play or Continue, off while a seed is made, the launch runs
 * or the target can't start. Subscribes to those. */
function PlayItem({ row }: { row: RunRow }) {
  const seedsBusy = useSeeds((s) => s.busy);

  const click = usePlay(row, "menu");
  const why = usePlayBlocked(row);

  const busy = useBusy();

  return (
    <DropdownMenuItem disabled={seedsBusy || busy || !!why} onSelect={click}>
      <Play />
      {row.state === "started" ? "Continue" : "Play"}
    </DropdownMenuItem>
  );
}
