import { Trash2 } from "lucide-react";
import { commands, type DevRoom } from "@/bindings";
import { WriteButton } from "@/features/map-view/room-card/write-button";
import { call } from "@/lib/api";

/** Props for {@link DropFetched}. */
interface DropFetchedProps {
  hash: string;
  /** The part Link fetches it from. */
  room: DevRoom;
}

/** That a check lies in another zone and Link fetches it from this one,
 * with a button to say he doesn't. */
export function DropFetched({ hash, room }: DropFetchedProps) {
  return (
    <span className="flex items-center gap-1 text-ink-faint">
      fetched from here
      <WriteButton
        icon
        aria-label={`Delete the fetch of check ${hash}`}
        write={() => call(commands.devDropFetched(room.leaf, hash, room.part))}
      >
        <Trash2 />
      </WriteButton>
    </span>
  );
}
