import { memo } from "react";
import type { LinkLine } from "@/bindings";
import { ArrowPath, type ArrowPathProps } from "@/features/map-view/arrow-path";
import { markKey } from "@/features/map-view/marks";
import { usePanelStore } from "@/features/map-view/panel-store";
import { type ShownArrow, useRun } from "@/features/map-view/rooms/use-arrows";
import { VIA_COLOR } from "@/features/map-view/rooms/via-color";
import { openPart, roomKey, roomOf } from "@/features/map-view/rooms-data";
import { useMetres } from "@/features/map-view/view-3d";
import { useChecks } from "@/stores/checks";

/** The way an arrow draws: a free one if any, else its first. */
const lead = (ways: LinkLine[]) =>
  ways.find((w) => w.line.needs === "always") ?? (ways[0] as LinkLine);

/** How an arrow shows while `picked`'s card is open: its own part's stand
 * out, and the rest fade. */
function shadeOf({ from, to }: ShownArrow, picked: string | null) {
  if (picked === roomKey(from) || picked === roomKey(to)) return "lit";
  return picked && roomOf(picked) ? "faded" : "plain";
}

/** Props for {@link LinkArrow}. */
interface LinkArrowProps {
  arrow: ShownArrow;
  r: number;
}

/** An arrow from one part to another, with a head on each end where its
 * links go both ways. Its colour is its way (walk, drop, climb…), a free
 * one's where it has one, dashed where every way needs something, its ways
 * in its hover card. While a part's card is open its own links stand out
 * and the rest fade. A click opens the card of the part it leads into, or
 * where that's open and it goes both ways the other's. Memoized: a map's
 * rooms read again are the same arrows but for what changed. */
export const LinkArrow = memo(function LinkArrow({ arrow, r }: LinkArrowProps) {
  const shade = useChecks((s) => shadeOf(arrow, s.picked));

  const { enter, leave } = usePanelStore().getState();

  const { from, to, ways, back, key } = arrow;

  const l = lead(ways);
  const colour = VIA_COLOR[l.via] ?? "var(--color-ink-muted)";
  const width = r * (shade === "lit" ? 0.36 : 0.28);
  const pin = markKey({ kind: "link", map: from.map, id: key });

  const open = () => {
    const there = useChecks.getState().picked === roomKey(to);
    openPart(back && there ? from : to);
  };

  return (
    // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
    <g
      data-ways={ways.length}
      data-pin={pin}
      role="button"
      tabIndex={-1}
      aria-label={`${l.line.what} from ${from.name} to ${to.name}${back ? ", both ways" : ""}`}
      opacity={{ lit: 1, plain: 0.9, faded: 0.15 }[shade]}
      className="pointer-events-auto cursor-pointer"
      onClick={open}
      // Not while a drag pans the map.
      onPointerEnter={(e) => !e.buttons && enter(pin)}
      onPointerLeave={leave}
    >
      <RunPath
        arrow={arrow}
        size={r}
        stroke="transparent"
        strokeWidth={r * 0.9}
        draw={(p) => p.line}
      />
      <RunPath
        arrow={arrow}
        size={r}
        stroke="var(--color-surface)"
        strokeWidth={width + r * 0.25}
        strokeLinejoin="round"
        draw={(p) => p.line + p.heads}
      />
      <RunPath
        arrow={arrow}
        size={r}
        data-via={l.via}
        stroke={colour}
        strokeWidth={width}
        strokeDasharray={
          l.line.needs === "always" ? undefined : `${r * 0.5} ${r * 0.25}`
        }
        draw={(p) => p.line}
      />
      <RunPath arrow={arrow} size={r} fill={colour} draw={(p) => p.heads} />
    </g>
  );
});

/** Props for {@link RunPath}. */
interface RunPathProps
  extends Omit<ArrowPathProps, "run" | "heights" | "both"> {
  arrow: ShownArrow;
}

/** One of an arrow's paths, where it runs, which a drag moves: it subscribes
 * to that. */
function RunPath({ arrow, ...path }: RunPathProps) {
  const run = useRun(arrow, useMetres(path.size));

  return (
    <ArrowPath
      run={run}
      heights={[arrow.from.y, arrow.to.y]}
      both={arrow.back !== null}
      {...path}
    />
  );
}
