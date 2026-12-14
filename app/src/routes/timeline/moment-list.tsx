import type { Timeline as Loaded } from "@/bindings";
import { type Line, lay, span } from "@/lib/timeline/layout";
import { MomentRow } from "@/routes/timeline/moment-row";
import { useUi } from "@/stores/ui";

/** A line's key: a break by its time, a moment by what it was and when. */
const lineKey = (line: Line) =>
  line.kind === "break"
    ? line.key
    : `${line.moment.time} ${line.moment.what.kind === "check" ? line.moment.what.hash : line.moment.what.area_name}`;

/** Props for {@link MomentList}. */
interface MomentListProps {
  timeline: Loaded;
}

/** The moments in order, as lines. It subscribes to whether area loads
 * show. */
export function MomentList({ timeline }: MomentListProps) {
  const areas = useUi((s) => s.timeline.areas);

  return (
    <ol className="divide-y divide-line">
      {lay(timeline.moments, areas).rows.map((line) => (
        <li key={lineKey(line)}>
          <Row line={line} />
        </li>
      ))}
    </ol>
  );
}

/** One line: a break's divider, or a moment. */
function Row({ line }: { line: Line }) {
  if (line.kind === "break") {
    return (
      <div className="flex items-center gap-3 px-5 py-3 text-ink-faint text-xs">
        <hr className="flex-1 border-line" />
        <span>Break, {span(line.seconds)}</span>
        <hr className="flex-1 border-line" />
      </div>
    );
  }

  return <MomentRow moment={line.moment} elapsed={line.elapsed} />;
}
