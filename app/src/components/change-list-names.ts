import { createContext, useMemo } from "react";
import type { Pick as ColorPick } from "@/bindings";
import { POOL_LABELS } from "@/lib/audio";
import {
  readPalettes,
  readPlando,
  readTracks,
  usePaletteKey,
} from "@/lib/catalogs";
import type { PaneChange } from "@/lib/drift";
import { checkLabels } from "@/lib/plando";
import { seasonWords } from "@/lib/season";
import { type Loaded, useLoad } from "@/lib/use-load";

/** Props for {@link Row}. */
export interface RowProps {
  label: string;
  before: string;
  after: string;
}

/** A color pick in words. */
function pickWords(pick: ColorPick | undefined) {
  if (pick === undefined || pick === "vanilla") return "Vanilla";
  if (pick === "random") return "Random";
  return [pick.hex, ...(pick.split ?? [])].join(" ").toUpperCase();
}

const capital = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

const NONE = async () => null;

/** A load's data once in, else undefined. */
const ok = <T>(l: Loaded<T | null>) =>
  l.status === "ok" ? (l.data ?? undefined) : undefined;

/** A change's label and values in words. */
export function usePaneNames(changes: PaneChange[]) {
  const needs = (kind: PaneChange["kind"]) =>
    changes.some((c) => c.kind === kind);

  const palettes = useLoad(
    needs("palette") ? readPalettes : NONE,
    usePaletteKey(),
  );
  const tracks = useLoad(needs("track") ? readTracks : NONE, null);
  const plando = useLoad(needs("pin") ? readPlando : NONE, null);

  // Kept for the same loads, so a draw of the list that changes none of
  // them hands the rows the same function.
  return useMemo(() => {
    const palette = new Map(ok(palettes)?.map((p) => [p.id, p.label]));
    const track = new Map(ok(tracks)?.map((t) => [t.id, t.label]));
    const pins = ok(plando);
    const check = new Map(
      [...checkLabels(pins?.checks ?? [])].map(([label, c]) => [c.hash, label]),
    );
    const item = new Map(pins?.items.map((i) => [i.actor, i.name]));
    return (c: PaneChange): RowProps => {
      switch (c.kind) {
        case "palette":
          return {
            label: palette.get(c.key) ?? c.key,
            before: pickWords(c.before),
            after: pickWords(c.after),
          };
        case "season":
          return {
            label: "Season",
            before: seasonWords(c.before),
            after: seasonWords(c.after),
          };
        case "lights":
          return {
            label: "Christmas lights",
            before: c.before ? "On" : "Off",
            after: c.after ? "On" : "Off",
          };
        case "pool": {
          const mode = (m?: string) => capital(m ?? "vanilla");
          return {
            label: `${POOL_LABELS[c.key as keyof typeof POOL_LABELS] ?? c.key} pool`,
            before: mode(c.before),
            after: mode(c.after),
          };
        }
        case "track": {
          const value = (v?: string) =>
            v === undefined
              ? "Its pool"
              : v === "vanilla"
                ? "Vanilla"
                : (track.get(v) ?? v);
          return {
            label: track.get(c.key) ?? c.key,
            before: value(c.before),
            after: value(c.after),
          };
        }
        case "pin": {
          const value = (v?: string) =>
            v === undefined ? "Not pinned" : (item.get(v) ?? v);
          return {
            label: check.get(c.key) ?? c.key,
            before: value(c.before),
            after: value(c.after),
          };
        }
        case "excluded": {
          const value = (v?: string) =>
            v === undefined ? "In the shuffle" : "Filler only";
          return {
            label: c.key,
            before: value(c.before),
            after: value(c.after),
          };
        }
      }
    };
  }, [palettes, tracks, plando]);
}

/** A change's label and values in words, from the {@link PaneNames}
 * around the row. */
export const PaneNamesContext = createContext<(c: PaneChange) => RowProps>(
  (c) => ({ label: c.key, before: "", after: "" }),
);
