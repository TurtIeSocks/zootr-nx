import { Ellipsis } from "lucide-react";
import { useState } from "react";
import type { RunRow } from "@/bindings";
import { Meter } from "@/components/meter";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { playedAgo, STATE_LABELS, versionOf } from "@/lib/runs";
import { DeleteDialog, RenameDialog } from "@/playthroughs/run-dialogs";
import { useChecks } from "@/stores/checks";
import { useConfig } from "@/stores/config";
import { go } from "@/stores/shell";

/** A started run's checks done, while its seed is the one tracked. */
function Done({ row }: { row: RunRow }) {
  const [id] = useChecks.usePath("id");
  const [done] = useChecks.usePath("done");
  const [total] = useChecks.usePath("total");
  if (row.state !== "started" || id === null || id !== row.seed?.id)
    return null;
  return (
    <Meter value={done} max={total}>
      {done}/{total}
    </Meter>
  );
}

/** The card's menu: Rename and Delete, each in a dialog of its own. */
function RunMenu({ row }: { row: RunRow }) {
  const [dialog, setDialog] = useState<"rename" | "delete">();
  const close = () => setDialog(undefined);
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={`${row.run.name} menu`}
            className="absolute top-2 right-2"
          >
            <Ellipsis />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          <DropdownMenuItem onSelect={() => setDialog("rename")}>
            Rename
          </DropdownMenuItem>
          <DropdownMenuItem onSelect={() => setDialog("delete")}>
            Delete
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <RenameDialog row={row} open={dialog === "rename"} onClose={close} />
      <DeleteDialog row={row} open={dialog === "delete"} onClose={close} />
    </>
  );
}

/** One playthrough, square: a click opens it on Play. */
export function RunCard({ row }: { row: RunRow }) {
  const [targets] = useConfig.usePath("config.targets");
  const { run, state } = row;
  const version = versionOf(row, targets);
  const played = playedAgo(row);
  return (
    <article className="relative aspect-square">
      <button
        type="button"
        onClick={() => go({ tab: "Play", run: run.id })}
        className="flex h-full w-full cursor-pointer flex-col gap-2 rounded-lg border border-line bg-surface p-4 text-left shadow-xs transition-colors duration-(--duration-fast) ease-out hover:bg-surface-hover"
      >
        <h2 className="line-clamp-2 pr-8 font-semibold text-[15px] leading-5">
          {run.name}
        </h2>
        {run.note && (
          <p className="line-clamp-2 text-[13px] text-ink-muted leading-[18px]">
            {run.note}
          </p>
        )}
        <div className="mt-auto flex flex-col gap-2">
          <p className="truncate text-ink-muted text-xs">
            {[run.target, version].filter(Boolean).join(" ")}
          </p>
          <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
            <Badge variant={run.kind.type === "ap" ? "ap" : "default"}>
              {run.kind.type === "ap" ? "AP" : "Standard"}
            </Badge>
            <span className="text-ink-muted text-xs">
              {[STATE_LABELS[state], played].filter(Boolean).join(" · ")}
            </span>
          </div>
          <Done row={row} />
        </div>
      </button>
      <RunMenu row={row} />
    </article>
  );
}
