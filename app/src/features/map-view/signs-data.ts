import { commands, type Warning } from "@/bindings";
import { atWork } from "@/features/map-view/at-work";
import { kept, useVersion } from "@/features/map-view/rooms-data";
import { call } from "@/lib/api";
import { type Loaded, useLoad } from "@/lib/use-load";

/** No map's signs. */
const NO_SIGNS: Warning[] = [];

/** A map's signs by `map@version`, none for no map. */
const loadSigns = kept(async (map) =>
  map
    ? atWork("Looking for what isn't mapped", () =>
        call(commands.devMapSigns(map)),
      )
    : NO_SIGNS,
);

/** Map `map`'s warning signs, read again for each version of the logic,
 * none for no map. */
export function useSigns(map: string | null): Loaded<Warning[]> {
  const version = useVersion();

  return useLoad(loadSigns, `${map ?? ""}@${version}`, true);
}

/** What a sign's card and its mark are called: its room's puzzle, or the
 * zone nothing leads into. */
export const signName = ({ room, puzzle }: Warning) =>
  puzzle ? `${room ?? "Unknown room"} puzzle` : `${room ?? "Zone"}, cut off`;
