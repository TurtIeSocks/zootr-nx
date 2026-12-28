import { useEffect } from "react";
import {
  coveredIn,
  setDrafts,
  stillOpen,
} from "@/features/map-view/link-drafts";
import { useRooms } from "@/features/map-view/rooms-data";
import { toast } from "@/lib/toast";
import { useShell } from "@/stores/shell";

/** How long typing in a rule rests before it's asked, in ms. */
const REST = 250;

/** Asks which drafts the rest cover, again as each is dropped or changed:
 * one that leaned on it is back in the list. Draws nothing. */
export function CoverLinkDrafts({ map }: { map: string }) {
  const found = useShell((s) => s.pages?.linkDrafts?.found);

  const rooms = useRooms(map);

  const data = rooms.status === "ok" ? rooms.data : null;

  useEffect(() => {
    if (!found || !data) return;
    let live = true;
    const timer = window.setTimeout(() => {
      coveredIn(stillOpen(found, data)).then(
        (covered) => live && setDrafts({ covered }),
        (e) => live && toast.error(e),
      );
    }, REST);
    return () => {
      live = false;
      window.clearTimeout(timer);
    };
  }, [found, data]);

  return null;
}
