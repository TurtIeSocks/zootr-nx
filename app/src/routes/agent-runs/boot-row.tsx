import { FolderOpen } from "lucide-react";
import type { BootRow as Row } from "@/bindings";
import { commands } from "@/bindings";
import { TipButton } from "@/components/tip-button";
import { onDay, outOf } from "@/features/runs";
import { call, message } from "@/lib/api";
import { toast } from "@/lib/toast";
import { cn } from "@/lib/utils";
import { bootName } from "@/stores/boots";
import { go } from "@/stores/shell";

/** Props for {@link BootRow}. */
interface BootRowProps {
  row: Row;
}

/** One game an agent started. A click opens its tracker when History still
 * has its seed. */
export function BootRow({ row }: BootRowProps) {
  const opens = !!row.played?.seed;

  return (
    <article
      className={cn(
        "relative rounded-md",
        opens &&
          "transition-colors duration-(--duration-fast) hover:bg-surface-hover",
      )}
    >
      {opens ? (
        <button
          type="button"
          onClick={() => go({ tab: "Checks", boot: row.id })}
          className={cn(LINE, "cursor-pointer")}
        >
          <Line row={row} />
        </button>
      ) : (
        <div className={LINE}>
          <Line row={row} />
        </div>
      )}
      <TipButton
        variant="ghost"
        label={`Show ${bootName(row)}'s save folder`}
        tip="Show the save folder"
        className="absolute inset-y-0 right-3 my-auto"
        onClick={() => reveal(row.id)}
      >
        <FolderOpen />
      </TipButton>
    </article>
  );
}

const LINE =
  "grid min-h-16 w-full grid-cols-[minmax(0,1fr)_auto_220px] items-center gap-4 rounded-md py-2.5 pr-14 pl-3 text-left";

/** Shows a game's save folder in the file manager. */
const reveal = (id: string) =>
  call(commands.bootReveal(id)).catch((e) => toast.error(message(e)));

/** What a row says: what was played, by whom, and how far it got. */
function Line({ row }: BootRowProps) {
  const { played, started, saved, found } = row;

  return (
    <>
      <div className="min-w-0">
        <h2 className="truncate font-semibold text-sm leading-5">
          {bootName(row)}
        </h2>
        {played && (
          <p className="mt-px truncate text-[12.5px] text-ink-muted leading-[17px]">
            {about(played)}
          </p>
        )}
      </div>
      <span className="text-[12.5px] text-ink-muted">
        {played && [played.target, played.session].filter(Boolean).join(" · ")}
      </span>
      <span className="text-right text-[12.5px] text-ink-muted tabular-nums">
        {started !== null && `Started ${onDay(started)} ${clock(started)}`}
        <small className="block text-[11.5px] text-ink-faint">
          {saved === null
            ? "Never saved"
            : `Saved ${clock(saved)}${found ? ` · ${outOf(found.found, found.total)}` : ""}`}
        </small>
      </span>
    </>
  );
}

/** What the seed is for: its note, else its number. */
function about({ seed }: NonNullable<Row["played"]>): string {
  if (!seed) return "Seed not in History";
  return seed.note.split("\n")[0]?.trim() || `Seed ${seed.id}`;
}

/** The time of day, from seconds: "01:41". */
const clock = (seconds: number) =>
  new Date(seconds * 1000).toLocaleTimeString(undefined, {
    hour: "2-digit",
    minute: "2-digit",
  });
