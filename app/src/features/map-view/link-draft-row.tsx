import { X } from "lucide-react";
import { useEffect, useRef } from "react";
import { Button } from "@/components/ui/button";
import { draftColor } from "@/features/map-view/draft-color";
import {
  dropDraft,
  pickDraft,
  ruleDraft,
} from "@/features/map-view/link-drafts";
import { isPart, partLabel, useRooms } from "@/features/map-view/rooms-data";
import { RuleBox } from "@/features/map-view/rule-box";
import { useRuleCheck } from "@/features/map-view/use-rule-check";
import { cn } from "@/lib/utils";
import type { DraftLine } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** Props for {@link LinkDraftRow}. */
interface LinkDraftRowProps {
  map: string;
  line: DraftLine;
}

/** One draft: its two zones, or its zone and the check fetched from it, its
 * kind and rule, and its drop. A click picks
 * it, on the map too, and opens its rule to change. */
export function LinkDraftRow({ map, line }: LinkDraftRowProps) {
  const picked = useShell((s) => s.pages?.linkDrafts?.picked === line.key);

  const rooms = useRooms(map);

  const row = useRef<HTMLLIElement>(null);

  // Picked on the map, it may be out of view.
  useEffect(() => {
    if (picked) row.current?.scrollIntoView({ block: "nearest" });
  }, [picked]);

  if (rooms.status !== "ok") return null;

  const { from, to } = line;
  const all = rooms.data.rooms;
  const label = (z: DraftLine["from"]) => partLabel(all, z.room, z.part);
  const end = typeof to === "string" ? to : label(to);
  const name = `${label(from)} ${line.keys.length > 1 ? "↔" : "→"} ${end}`;
  const place = all.find((r) => isPart(r, from))?.place ?? "";

  return (
    <li
      ref={row}
      className={cn("rounded px-1 py-0.5", picked && "bg-surface-sunken")}
    >
      <div className="flex items-center gap-1.5 text-xs">
        <button
          type="button"
          aria-pressed={picked}
          className="min-w-0 flex-1 text-left"
          onClick={() => pickDraft(line.key)}
        >
          <span className="block truncate">{name}</span>
          <span className="flex items-center gap-1 text-[11px] text-ink-faint">
            <span
              aria-hidden
              className="size-2 shrink-0 rounded-full"
              style={{ background: draftColor(line) }}
            />
            {line.via ?? "check"}
            <code className="truncate">{line.needs}</code>
          </span>
        </button>
        <Button
          size="icon-sm"
          variant="ghost"
          className="size-6"
          aria-label={`Drop ${name}`}
          onClick={() => dropDraft(line)}
        >
          <X />
        </Button>
      </div>
      {picked && <DraftRule place={place} line={line} name={name} />}
    </li>
  );
}

/** Props for {@link DraftRule}. */
interface DraftRuleProps {
  place: string;
  line: DraftLine;
  name: string;
}

/** The rule of the draft picked, to change, and what it's drafted by. */
function DraftRule({ place, line, name }: DraftRuleProps) {
  const refused = useRuleCheck(place, line.needs);

  return (
    <div
      className="group/rule mt-1 pb-1"
      data-refused={refused ? "" : undefined}
    >
      <RuleBox
        place={place}
        value={line.needs}
        onChange={(needs) => ruleDraft(line, needs)}
        label={`Needs of ${name}`}
      />
      <p
        role={refused ? "alert" : undefined}
        className={cn(
          "mt-0.5 text-[11px]",
          refused ? "text-danger-ink" : "text-ink-faint",
        )}
      >
        {refused ?? line.why}
      </p>
    </div>
  );
}
