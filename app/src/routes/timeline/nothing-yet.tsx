import type { Timeline as Loaded } from "@/bindings";
import { lay } from "@/lib/timeline/layout";
import { useUi } from "@/stores/ui";

/** Props for {@link NothingYet}. */
interface NothingYetProps {
  timeline: Loaded;
}

/** Says so while no line shows. It subscribes to whether area loads show. */
export function NothingYet({ timeline }: NothingYetProps) {
  const areas = useUi((s) => s.timeline.areas);

  if (lay(timeline.moments, areas).rows.length > 0) return null;

  if (timeline.untimed.length > 0) return null;

  return (
    <p className="px-4 py-8 text-center text-[13px] text-ink-muted">
      Nothing yet. Checks show here as Link gets them.
    </p>
  );
}
