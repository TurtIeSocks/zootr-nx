import type { Area } from "@/bindings";
import { useLoad } from "@/lib/use-load";
import { useUi } from "@/stores/ui";
import { loadSkins, type SkinData } from "./load";

/** What the walls of `area`'s ground `ground` look like: none for one that's
 * no dungeon, with the Debug menu's box off, or till they're read. */
export function useSkins(area: Area, ground: string): SkinData | null {
  const on = useUi((s) => s.mapGroundSkins);

  const loaded = useLoad(loadSkins, ground, on && area.dungeon);

  const skins = loaded.status === "ok" ? loaded.data : null;

  return skins?.ground === ground ? skins : null;
}
