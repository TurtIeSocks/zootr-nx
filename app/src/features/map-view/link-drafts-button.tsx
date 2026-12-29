import { Waypoints } from "lucide-react";
import { TipButton } from "@/components/tip-button";
import {
  closeLinkDrafts,
  openLinkDrafts,
} from "@/features/map-view/link-drafts";
import { useLevelMap } from "@/features/map-view/rooms-data";
import { useShell } from "@/stores/shell";

/** Takes the link drafts out or puts them away, lit while they're out. */
export function LinkDraftsButton() {
  const on = useShell((s) => s.pages?.linkDrafts !== undefined);

  const map = useLevelMap();

  return (
    <TipButton
      label="Draft links"
      pressed={on}
      variant={on ? "selected" : "secondary"}
      className="shadow-md"
      disabled={!map && !on}
      tip={
        on
          ? "Put the drafts away (Esc)"
          : map
            ? "Draft the links the zones don't have yet"
            : "Open an area first: links join its zones"
      }
      onClick={() => (on || !map ? closeLinkDrafts() : openLinkDrafts(map))}
    >
      <Waypoints />
    </TipButton>
  );
}
