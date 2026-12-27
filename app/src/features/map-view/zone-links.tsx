import type { DevRoom, LinkLine } from "@/bindings";
import { OnFloor } from "@/features/map-view/on-floor";
import { usePanelStore } from "@/features/map-view/panel-store";
import { nameOf } from "@/features/map-view/part-title";
import { isPart, partName, roomKey } from "@/features/map-view/rooms-data";
import { near, useStoodAll, useView3d } from "@/features/map-view/view-3d";
import { linkZones, startLink } from "@/features/map-view/zone-link";
import { type Meeting, meeting } from "@/lib/map/borders";
import { type Corner, type Rings, ringsOf } from "@/lib/map/rings";
import { beside, heightAt } from "@/lib/map/snap";
import { useShell } from "@/stores/shell";

/** Props for {@link ZoneLinks}. */
interface ZoneLinksProps {
  map: string;
  /** The zones whose marks show, the one open first. */
  zones: DevRoom[];
  /** Every zone on the floor. */
  all: DevRoom[];
  links: LinkLine[];
  r: number;
}

/** Whether a link joins `a` and `b`, either way. */
const linked = (links: LinkLine[], a: DevRoom, b: DevRoom) =>
  links.some((l) => {
    const from = { room: l.from_room, part: l.from };
    const to = { room: l.to, part: l.to_part };
    return (
      (isPart(a, from) && isPart(b, to)) || (isPart(b, from) && isPart(a, to))
    );
  });

/** A mark where two zones of a place meet (map debug tools spec, 3): a
 * click links them, or where a link does already, starts another. Subscribes to the outlines
 * being changed, so one shows as soon as they snap. */
export function ZoneLinks({ map, zones, all, links, r }: ZoneLinksProps) {
  const edits = useShell((s) => s.pages?.zoneEdits);

  const ringsNow = (z: DevRoom) =>
    edits?.[roomKey({ map, ...z })] ?? ringsOf(z.outline, z.heights);

  return zones.flatMap((a, i) =>
    all
      .filter((b) => b.place === a.place && !zones.slice(0, i + 1).includes(b))
      .flatMap((b) => {
        const met = meeting(ringsNow(a), ringsNow(b));
        const side = (zone: DevRoom) => ({ zone, rings: ringsNow(zone) });
        return met
          ? [
              <LinkPlus
                key={`${partName(a.room, a.part)}:${partName(b.room, b.part)}`}
                map={map}
                from={side(a)}
                to={side(b)}
                met={met}
                more={linked(links, a, b)}
                r={r}
              />,
            ]
          : [];
      }),
  );
}

/** One of two zones that meet. */
interface Side {
  zone: DevRoom;
  /** Its outline as it shows now. */
  rings: Rings;
}

/** How high two floors are apart before it's said, in m: less is a slope,
 * or a step. */
const LEDGE = 0.5;

/** Where `side` stands beside `p`, where it meets another: on the border
 * itself both may be on the one floor. */
const standBy = ({ zone, rings }: Side, p: Corner) => ({
  at: beside(rings, p),
  on: near(heightAt(rings, p) ?? zone.height),
});

/** How far up it is from one side to the other where they meet, as its name
 * says it: nothing on one level, or on the 2D map, which knows no
 * heights. */
function useRise({
  from,
  to,
  met,
}: Pick<LinkPlusProps, "from" | "to" | "met">) {
  const view = useView3d();

  const [low = 0, high = 0] = useStoodAll([
    standBy(from, met.at),
    standBy(to, met.at),
  ]);

  const rise = high - low;

  if (!view || !(Math.abs(rise) >= LEDGE)) return "";

  return `, ${Math.abs(rise).toFixed(1)} m ${rise > 0 ? "up" : "down"}`;
}

/** Props for {@link LinkPlus}. */
interface LinkPlusProps {
  map: string;
  from: Side;
  to: Side;
  met: Meeting;
  /** A link joins the two already. */
  more: boolean;
  r: number;
}

/** The mark: a plus on the border, or beside the corner where that's all
 * that touches, which has a handle of its own. Hollow where the two are
 * linked. */
function LinkPlus({ map, from, to, met, more, r }: LinkPlusProps) {
  const panel = usePanelStore();
  const rise = useRise({ from, to, met });

  const [a, b] = [from.zone, to.zone];
  const link = () =>
    more ? startLink(map, a, b) : void linkZones(panel, map, a, b);
  const name = `${more ? "Add another link between" : "Link"} ${nameOf(a)} and ${nameOf(b)}${rise}`;
  const [mark, on] = ["var(--color-focus)", "var(--color-surface)"];
  const off = met.border ? 0 : -r * 1.5;
  const arm = r * 0.4;

  return (
    // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
    <g
      role="button"
      tabIndex={0}
      aria-label={name}
      className="group pointer-events-auto cursor-pointer"
      onClick={link}
      onDoubleClick={(e) => e.stopPropagation()}
      onKeyDown={(e) => e.key === "Enter" && link()}
    >
      <title>{name}</title>
      <OnFloor at={met.at} on={standBy(from, met.at).on}>
        <circle
          cy={off}
          r={r * 0.75}
          fill={more ? on : mark}
          stroke={more ? mark : on}
          strokeWidth={r * 0.15}
          className="group-hover:brightness-125"
        />
        <path
          d={`M${-arm} ${off}h${arm * 2}M0 ${off - arm}v${arm * 2}`}
          stroke={more ? mark : on}
          strokeWidth={r * 0.2}
          strokeLinecap="round"
        />
      </OnFloor>
    </g>
  );
}
