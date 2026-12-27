import { useEffect, useState } from "react";
import type { Area, Variant } from "@/bindings";
import type { Box, Level } from "@/lib/map/levels";
import { type Art, areaArt, dropArt, dungeonArt } from "./art";

/** An area's art, none where there's no picture to be had. */
interface Painted {
  area: string;
  art: Art | null;
}

/** The art of `area` at `level`, over `frame`: a dungeon's is each floor's
 * as `ways` has it, the lowest first. Another way of drawing it stays up while
 * the next loads, another area's doesn't: undefined till it's in. */
export function useArt(
  area: Area,
  { age }: Level,
  frame: Box,
  ways: Variant[],
): Art | null | undefined {
  const [painted, setPainted] = useState<Painted | null>(null);

  const { name } = area;
  // Its text, which stays the same while the names do.
  const wanted = JSON.stringify(
    area.dungeon ? ways.map((f) => f.layers) : area.pictures[age],
  );

  useEffect(() => {
    let live = true;
    const names: string[][] | string | null = JSON.parse(wanted);
    const loads =
      typeof names === "string"
        ? areaArt(names, frame)
        : dungeonArt(names ?? []);
    void loads
      .catch(() => null)
      .then((art) => (live ? setPainted({ area: name, art }) : dropArt(art)));
    return () => {
      live = false;
    };
  }, [name, wanted, frame]);

  useEffect(() => () => dropArt(painted?.art ?? null), [painted]);

  return painted?.area === name ? painted.art : undefined;
}
