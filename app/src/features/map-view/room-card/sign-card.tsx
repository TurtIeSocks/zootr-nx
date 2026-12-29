import { commands, type DevRooms, type Unnamed } from "@/bindings";
import { InlineError } from "@/components/callout";
import { CardError } from "@/features/map-view/room-card/card-error";
import { CardHead } from "@/features/map-view/room-card/card-head";
import { GoTo } from "@/features/map-view/room-card/go-to";
import { SaveField } from "@/features/map-view/room-card/save-field";
import { Section } from "@/features/map-view/room-card/section";
import { openPart, partLabel, partName } from "@/features/map-view/rooms-data";
import { signName, useSigns } from "@/features/map-view/signs-data";
import { call } from "@/lib/api";

/** Props for {@link SignCard}. */
interface SignCardProps {
  map: string;
  /** The sign's id. */
  id: string;
  data: DevRooms;
  onClose: () => void;
}

/** What a warning sign stands on (unmapped signs spec, 2): a puzzle, or a
 * zone no link leads into. */
export function SignCard({ map, id, data, onClose }: SignCardProps) {
  const signs = useSigns(map);

  if (signs.status !== "ok")
    return (
      <>
        <CardHead heading="Not mapped" onClose={onClose} />
        <InlineError
          error={signs.status === "error" ? signs.error : undefined}
        />
      </>
    );

  const sign = signs.data.find((s) => s.id === id);

  if (!sign)
    return (
      <>
        <CardHead heading="Not mapped" onClose={onClose} />
        <p className="mt-1 text-ink-faint text-xs">This one is mapped now.</p>
      </>
    );

  return (
    <>
      <CardHead heading={`⚠️ ${signName(sign)}`} onClose={onClose} />
      <CardError />
      {sign.puzzle ? (
        <Puzzle puzzle={sign.puzzle} leaf={sign.leaf} />
      ) : (
        <CutOff map={map} id={id} data={data} />
      )}
    </>
  );
}

/** Props for {@link Puzzle}. */
interface PuzzleProps {
  puzzle: Unnamed;
  /** The leaf of its room, none where the logic has no such room. */
  leaf: string | null;
}

/** A puzzle's pieces and flags, and a note that calls it mapped. */
function Puzzle({ puzzle, leaf }: PuzzleProps) {
  const counts = new Map<string, number>();
  for (const { what } of puzzle.pieces)
    counts.set(what, (counts.get(what) ?? 0) + 1);

  return (
    <>
      <Section name="Pieces">
        {[...counts].map(([what, n]) => (
          <li key={what} className="mt-1 text-xs">
            {n > 1 ? `${n} × ${what}` : what}
          </li>
        ))}
      </Section>
      <Section name="Flags">
        {puzzle.flags.map((flag) => (
          <li key={flag} className="mt-1 break-all font-mono text-xs">
            {flag}
          </li>
        ))}
      </Section>
      <Section
        name="Covered already?"
        none={leaf ? undefined : "The logic has no room here to note it in."}
      >
        {leaf && (
          <li>
            <SaveField
              value=""
              label="Why it's mapped"
              placeholder="Why no rule needs to name it"
              verb="Mapped"
              save={(why) =>
                call(commands.devSetMapped(leaf, puzzle.graph, why))
              }
            />
          </li>
        )}
      </Section>
    </>
  );
}

/** What a cut-off zone needs, and the way to its card. */
function CutOff({ map, id, data }: Omit<SignCardProps, "onClose">) {
  const zone = data.rooms.find((r) => partName(r.room, r.part) === id);

  return (
    <div className="mt-1 text-xs">
      <p className="text-ink-muted">
        No link leads into this zone. The sign goes once one does.
      </p>
      {zone && (
        <GoTo
          onOpen={() => openPart({ map, room: zone.room, part: zone.part })}
        >
          {`Open ${partLabel(data.rooms, zone.room, zone.part)}`}
        </GoTo>
      )}
    </div>
  );
}
