import { X } from "lucide-react";
import { useEffect, useRef } from "react";
import { Button } from "@/components/ui/button";
import {
  dropDraft,
  pickDraft,
  ruleDraft,
} from "@/features/map-view/link-drafts";
import { viaColor } from "@/features/map-view/rooms";
import { isPart, partLabel, useRooms } from "@/features/map-view/rooms-data";
import { RuleBox } from "@/features/map-view/rule-box";
import { useRuleCheck } from "@/features/map-view/use-rule-check";
import { cn } from "@/lib/utils";
import type { LinkPair } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** Props for {@link LinkDraftRow}. */
interface LinkDraftRowProps {
  map: string;
  pair: LinkPair;
}

/** One draft: its two zones, its kind and rule, and its drop. A click picks
 * it, on the map too, and opens its rule to change. */
export function LinkDraftRow({ map, pair }: LinkDraftRowProps) {
  const picked = useShell((s) => s.pages?.linkDrafts?.picked === pair.key);

  const rooms = useRooms(map);

  const row = useRef<HTMLLIElement>(null);

  // Picked on the map, it may be out of view.
  useEffect(() => {
    if (picked) row.current?.scrollIntoView({ block: "nearest" });
  }, [picked]);

  if (rooms.status !== "ok") return null;

  const { there, back } = pair;
  const all = rooms.data.rooms;
  const from = partLabel(all, there.room, there.at.from);
  const to = partLabel(all, there.at.to, there.at.to_part);
  const name = `${from} ${back ? "↔" : "→"} ${to}`;
  const room = { room: there.room, part: there.at.from };
  const place = all.find((r) => isPart(r, room))?.place ?? "";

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
          onClick={() => pickDraft(pair.key)}
        >
          <span className="block truncate">{name}</span>
          <span className="flex items-center gap-1 text-[11px] text-ink-faint">
            <span
              aria-hidden
              className="size-2 shrink-0 rounded-full"
              style={{ background: viaColor(there.at.via) }}
            />
            {there.at.via}
            <code className="truncate">{there.needs}</code>
          </span>
        </button>
        <Button
          size="icon-sm"
          variant="ghost"
          className="size-6"
          aria-label={`Drop ${name}`}
          onClick={() => dropDraft(pair)}
        >
          <X />
        </Button>
      </div>
      {picked && <DraftRule place={place} pair={pair} name={name} />}
    </li>
  );
}

/** Props for {@link DraftRule}. */
interface DraftRuleProps {
  place: string;
  pair: LinkPair;
  name: string;
}

/** The rule of the draft picked, to change, and what it's drafted by. */
function DraftRule({ place, pair, name }: DraftRuleProps) {
  const { there } = pair;

  const refused = useRuleCheck(place, there.needs);

  return (
    <div
      className="group/rule mt-1 pb-1"
      data-refused={refused ? "" : undefined}
    >
      <RuleBox
        place={place}
        value={there.needs}
        onChange={(needs) => ruleDraft(pair, needs)}
        label={`Needs of ${name}`}
      />
      <p
        role={refused ? "alert" : undefined}
        className={cn(
          "mt-0.5 text-[11px]",
          refused ? "text-danger-ink" : "text-ink-faint",
        )}
      >
        {refused ?? there.why}
      </p>
    </div>
  );
}
