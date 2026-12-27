import type { DevRoom, LinkLine } from "@/bindings";
import { usePanelStore } from "@/features/map-view/panel-store";
import { nameOf } from "@/features/map-view/part-title";
import { isPart, partName, roomKey } from "@/features/map-view/rooms-data";
import { linkZones, startLink } from "@/features/map-view/zone-link";
import { type Meeting, meeting } from "@/lib/map/borders";
import { ringsOf } from "@/lib/map/rings";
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
    edits?.[roomKey({ map, ...z })] ?? ringsOf(z.outline);

  return zones.flatMap((a, i) =>
    all
      .filter((b) => b.place === a.place && !zones.slice(0, i + 1).includes(b))
      .flatMap((b) => {
        const met = meeting(ringsNow(a), ringsNow(b));
        return met
          ? [
              <LinkPlus
                key={`${partName(a.room, a.part)}:${partName(b.room, b.part)}`}
                map={map}
                from={a}
                to={b}
                met={met}
                more={linked(links, a, b)}
                r={r}
              />,
            ]
          : [];
      }),
  );
}

/** Props for {@link LinkPlus}. */
interface LinkPlusProps {
  map: string;
  from: DevRoom;
  to: DevRoom;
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

  const link = () =>
    more ? startLink(map, from, to) : void linkZones(panel, map, from, to);
  const name = `${more ? "Add another link between" : "Link"} ${nameOf(from)} and ${nameOf(to)}`;
  const [mark, on] = ["var(--color-focus)", "var(--color-surface)"];
  const [x, z] = [met.at[0], met.at[1] - (met.border ? 0 : r * 1.5)];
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
      <circle
        cx={x}
        cy={z}
        r={r * 0.75}
        fill={more ? on : mark}
        stroke={more ? mark : on}
        strokeWidth={r * 0.15}
        className="group-hover:brightness-125"
      />
      <path
        d={`M${x - arm} ${z}h${arm * 2}M${x} ${z - arm}v${arm * 2}`}
        stroke={more ? mark : on}
        strokeWidth={r * 0.2}
        strokeLinecap="round"
      />
    </g>
  );
}
