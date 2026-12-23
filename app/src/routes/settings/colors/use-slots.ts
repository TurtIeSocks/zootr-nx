import { useEffect, useState } from "react";
import { commands, type PaletteView, type Picked } from "@/bindings";
import { call } from "@/lib/api";

/** Each slot's color: vanilla without a pick, the split colors when
 * split, else the pick and what the others follow it to. */
export function useSlots({
  palette,
  picked,
}: {
  palette?: PaletteView;
  picked: Picked | null;
}): string[] {
  const [followed, setFollowed] = useState<string[]>([]);

  const hex = picked && !picked.split?.length ? picked.hex : null;
  const id = palette?.id;

  useEffect(() => {
    if (!id || !hex) return;
    let live = true;
    call(commands.colorsFollow(id, hex)).then((s) => live && setFollowed(s));
    return () => {
      live = false;
    };
  }, [id, hex]);

  if (!palette) return [];

  if (!picked) return palette.vanilla;

  if (picked.split?.length) return [picked.hex, ...picked.split];

  return followed[0] === picked.hex
    ? followed
    : palette.vanilla.map(() => picked.hex);
}
