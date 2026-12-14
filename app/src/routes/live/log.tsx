import { type ReactNode, type RefObject, useRef } from "react";
import { Tail } from "@/components/log-view/tail";
import { isRow } from "@/lib/live/rows";
import { FreshScope } from "@/routes/live/fresh-scope";
import { LiveHeader } from "@/routes/live/live-header";
import { LiveRow } from "@/routes/live/live-row";
import { NoteRow } from "@/routes/live/note-row";
import { Room, useColumnsStyle, useRoom } from "@/routes/live/use-columns";
import { useShown } from "@/routes/live/use-shown";
import { useLive } from "@/stores/live";

/** The rows shown, in a box that follows new ones. The one part that
 * redraws as rows arrive; each row already drawn skips its redraw. */
export function Log() {
  const shown = useShown();
  const box = useRef<HTMLDivElement>(null);

  return (
    <Tail
      shown={shown}
      next={() => useLive.getPath("next")}
      box={box}
      empty={<Empty />}
    >
      <RoomScope box={box}>
        <FreshScope>
          <ColumnsBox>
            <LiveHeader />
            <Dropped />
            {shown.map((i) =>
              isRow(i) ? (
                <LiveRow key={i.id} row={i} />
              ) : (
                <NoteRow key={i.id} note={i} />
              ),
            )}
          </ColumnsBox>
        </FreshScope>
      </RoomScope>
    </Tail>
  );
}

/** Props for {@link RoomScope}. */
interface RoomScopeProps {
  box: RefObject<HTMLDivElement | null>;
  children: ReactNode;
}

/** Gives the rows inside the width of `box`. Holds the width as local
 * state, so a resize redraws this and what reads it, not the log. */
function RoomScope({ box, children }: RoomScopeProps) {
  return <Room.Provider value={useRoom(box)}>{children}</Room.Provider>;
}

/** What the log says with nothing in it. */
function Empty() {
  const state = useLive((s) => s.status.state);

  return state === "Recording"
    ? "Waiting for changes"
    : "Recording starts when the game does";
}

/** How many older rows went to the session log only. */
function Dropped() {
  const dropped = useLive((s) => s.dropped);

  if (dropped === 0) return null;

  return (
    <p className="px-4 py-1 font-sans text-ink-faint">
      {dropped} older rows are only in the session log.
    </p>
  );
}

/** Props for {@link ColumnsBox}. */
interface ColumnsBoxProps {
  children: ReactNode;
}

/** Sets the column widths for the rows inside, fit to the log's width. A
 * divider drag redraws only this box, not the rows, whose elements stay
 * the same. */
function ColumnsBox({ children }: ColumnsBoxProps) {
  return (
    // Only a log too narrow for every column's minimum scrolls sideways.
    <div className="min-w-fit" style={useColumnsStyle()}>
      {children}
    </div>
  );
}
