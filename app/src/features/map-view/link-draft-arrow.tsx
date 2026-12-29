import { ArrowPath, type ArrowPathProps } from "@/features/map-view/arrow-path";
import { draftColor } from "@/features/map-view/draft-color";
import { pickDraft } from "@/features/map-view/link-drafts";
import type { Corner } from "@/lib/map/rings";
import type { DraftLine } from "@/stores/moments-pages";
import { useShell } from "@/stores/shell";

/** Props for {@link LinkDraftArrow}. */
interface LinkDraftArrowProps {
  line: DraftLine;
  r: number;
}

/** A draft on the map: dashed, in its kind's colour, over the tint of what's
 * picked. A click picks it on the card. */
export function LinkDraftArrow({ line, r }: LinkDraftArrowProps) {
  const { key, needs } = line;
  const [a, b] = line.ends.map(([x, z]): Corner => [x ?? 0, z ?? 0]);

  if (!a || !b) return null;

  const via = line.via ?? "check";
  const colour = draftColor(line);
  const [from, to] = line.heights;
  const path = {
    run: { ends: [a, b], bow: 0 },
    heights: [from ?? 0, to ?? 0],
    size: r,
    both: line.keys.length > 1,
  } satisfies Partial<ArrowPathProps>;

  return (
    // biome-ignore lint/a11y/useSemanticElements: an SVG mark has no button element
    <g
      role="button"
      tabIndex={-1}
      aria-label={`Drafted ${via}, needs ${needs}`}
      data-link-draft={key}
      className="pointer-events-auto cursor-pointer"
      onClick={() => pickDraft(key)}
    >
      <title>{`${via}: ${needs}`}</title>
      <ArrowPath
        {...path}
        stroke="transparent"
        strokeWidth={r * 0.9}
        draw={(p) => p.line}
      />
      <Rim path={path} draft={key} />
      <Dashes path={path} draft={key} colour={colour} />
      <ArrowPath {...path} fill={colour} draw={(p) => p.heads} />
    </g>
  );
}

/** Props for {@link Rim} and {@link Dashes}. */
interface LineProps {
  path: Pick<ArrowPathProps, "run" | "heights" | "size" | "both">;
  draft: string;
  colour: string;
}

const usePicked = (draft: string) =>
  useShell((s) => s.pages?.linkDrafts?.picked === draft);

const widthOf = (size: number, picked: boolean) => size * (picked ? 0.4 : 0.28);

/** The edge round it, which stands it off the ground. */
function Rim({ path, draft }: Omit<LineProps, "colour">) {
  const picked = usePicked(draft);

  return (
    <ArrowPath
      {...path}
      stroke={picked ? "var(--color-focus)" : "var(--color-surface)"}
      strokeWidth={widthOf(path.size, picked) + path.size * 0.3}
      strokeLinejoin="round"
      draw={(p) => p.line + p.heads}
    />
  );
}

function Dashes({ path, draft, colour }: LineProps) {
  const picked = usePicked(draft);

  return (
    <ArrowPath
      {...path}
      stroke={colour}
      strokeWidth={widthOf(path.size, picked)}
      strokeDasharray={`${path.size * 0.25} ${path.size * 0.2}`}
      draw={(p) => p.line}
    />
  );
}
